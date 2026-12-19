//! Request, ban, byte-rate and memory limits of the node.

mod persistence;

use crate::clock::Clock;
pub(crate) use persistence::AbuseStore;
use persistence::{BucketSnapshot, Persistence, ReputationSnapshot};
use std::collections::HashMap;
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::{Duration, Instant};

/// Buckets kept before idle ones are dropped: bounds the map against rotating peer IDs.
const MAX_BUCKETS: usize = 10_000;

struct Bucket {
    available: u32,
    refill: Instant,
    seen: Instant,
}

/// Buckets per key with the last time idle ones were dropped.
type Buckets = (HashMap<Vec<u8>, Bucket>, Instant);

/// A request-rate bucket per key (peer ID, IP group or sender key), dropping idle ones once a
/// second and at `MAX_BUCKETS`.
pub struct PeerRateLimiter {
    limiters: Arc<RwLock<Buckets>>,
    messages_per_second: u32,
    clock: Clock,
    persistence: Option<Persistence>,
}

impl PeerRateLimiter {
    /// Allows `messages_per_second` units per key; zero refuses every nonzero charge.
    #[must_use]
    pub fn new(messages_per_second: u32) -> Self {
        Self::with_clock(messages_per_second, Clock::system())
    }

    /// [`Self::new`] reading time from `clock`.
    #[must_use]
    pub fn with_clock(messages_per_second: u32, clock: Clock) -> Self {
        Self {
            limiters: Arc::new(RwLock::new((HashMap::new(), clock.instant()))),
            messages_per_second,
            clock,
            persistence: None,
        }
    }

    /// A bucket whose active windows are restored and saved by a clean shutdown.
    pub(crate) fn persistent(
        messages_per_second: u32,
        clock: Clock,
        store: &Arc<AbuseStore>,
        namespace: &'static str,
    ) -> crate::Result<Self> {
        let persistence = store.persistent(namespace);
        let now = clock.instant();
        let wall = persistence::wall_time(&clock, now);
        let mut limiters = HashMap::new();
        for (key, saved) in persistence.load_buckets(messages_per_second, &clock)? {
            let remaining = u64::try_from(saved.refill_at.saturating_sub(wall))
                .unwrap_or(u64::MAX)
                .min(1_000_000_000);
            let refill = if saved.refill_at > wall {
                now.checked_add(Duration::from_nanos(remaining))
                    .unwrap_or(now)
            } else {
                let elapsed = u64::try_from(wall.saturating_sub(saved.refill_at))
                    .unwrap_or(u64::MAX)
                    .min(1_000_000_000);
                now.checked_sub(Duration::from_nanos(elapsed))
                    .unwrap_or(now)
            };
            limiters.insert(
                key,
                Bucket {
                    available: saved.available,
                    refill,
                    seen: now,
                },
            );
        }
        Ok(Self {
            limiters: Arc::new(RwLock::new((limiters, now))),
            messages_per_second,
            clock,
            persistence: Some(persistence),
        })
    }

    /// Keep the clock fixed for assertions about a single quota window.
    #[cfg(test)]
    pub(crate) fn frozen(messages_per_second: u32) -> Self {
        Self::with_clock(messages_per_second, crate::clock::Manual::new().clock())
    }

    /// Charges one request to `peer_id`; false when its bucket is empty.
    #[must_use]
    pub fn check_limit(&self, peer_id: &str) -> bool {
        self.check_units(peer_id, 1)
    }

    /// Charges the complete operation atomically; an insufficient bucket spends no units.
    #[must_use]
    pub fn check_units(&self, peer_id: &str, units: u32) -> bool {
        let Some(units) = NonZeroU32::new(units) else {
            return false;
        };
        let Some(rate) = NonZeroU32::new(self.messages_per_second) else {
            return false;
        };
        let mut guard = self
            .limiters
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        let (limiters, pruned) = &mut *guard;

        let now = self.clock.instant();
        let second = Duration::from_secs(1);
        // Not only at the cap: one-off keys (fresh peer IDs) would hold the map at its high water.
        if limiters.len() >= MAX_BUCKETS || now.saturating_duration_since(*pruned) >= second {
            // A bucket unused for a second has refilled: dropping it changes nothing.
            limiters.retain(|_, bucket| now.saturating_duration_since(bucket.seen) < second);
            *pruned = now;
        }
        let key = self
            .persistence
            .as_ref()
            .map_or_else(|| peer_id.as_bytes().to_vec(), |saved| saved.hash(peer_id));
        if !limiters.contains_key(&key) && limiters.len() >= MAX_BUCKETS {
            return false;
        }
        let limiter = limiters.entry(key).or_insert_with(|| Bucket {
            available: rate.get(),
            refill: now,
            seen: now,
        });
        limiter.seen = now;
        refill(limiter, rate.get(), now);
        let was_full = limiter.available == rate.get();
        if limiter.available < units.get() {
            return false;
        }
        limiter.available = limiter.available.saturating_sub(units.get());
        if was_full {
            limiter.refill = now.checked_add(refill_period(rate.get())).unwrap_or(now);
        }
        true
    }

    /// Keys with a bucket.
    #[must_use]
    pub fn get_active_peers(&self) -> usize {
        self.limiters
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .0
            .len()
    }
}

impl Drop for PeerRateLimiter {
    fn drop(&mut self) {
        let Some(persistence) = &self.persistence else {
            return;
        };
        let guard = self.limiters.read().unwrap_or_else(PoisonError::into_inner);
        let snapshots = guard
            .0
            .iter()
            .filter(|(_, bucket)| bucket.available < self.messages_per_second)
            .map(|(key, bucket)| {
                (
                    key.as_slice(),
                    BucketSnapshot {
                        available: bucket.available,
                        refill_at: persistence::wall_time(&self.clock, bucket.refill),
                    },
                )
            })
            .collect::<Vec<_>>();
        if let Err(error) = persistence.save_buckets(&snapshots, &self.clock) {
            tracing::warn!(%error, "could not persist request-rate budgets");
        }
    }
}

fn refill_period(rate: u32) -> Duration {
    Duration::from_nanos(1_000_000_000u64.div_ceil(u64::from(rate.max(1))))
}

fn refill(bucket: &mut Bucket, rate: u32, now: Instant) {
    if bucket.available >= rate {
        bucket.available = rate;
        bucket.refill = now;
        return;
    }
    let period = refill_period(rate);
    if now < bucket.refill {
        return;
    }
    let missing = rate.saturating_sub(bucket.available);
    let gained = u32::try_from(
        now.saturating_duration_since(bucket.refill)
            .as_nanos()
            .checked_div(period.as_nanos())
            .unwrap_or(0)
            .saturating_add(1)
            .min(u128::from(missing)),
    )
    .unwrap_or(missing);
    if gained == 0 {
        return;
    }
    bucket.available = bucket.available.saturating_add(gained);
    bucket.refill = if bucket.available == rate {
        now
    } else {
        bucket
            .refill
            .checked_add(period.saturating_mul(gained))
            .unwrap_or(now)
    };
}

/// Local misbehaviour score per peer: refused floods and bad signatures. Nothing is shared with
/// other nodes. shortcut: peer-ID bans rotate freely while IP groups bound them; revisit if that changes.
pub struct Reputation {
    strikes: u32,
    ban: Duration,
    peers: Mutex<HashMap<Vec<u8>, (u32, Instant)>>,
    clock: Clock,
    persistence: Option<Persistence>,
}

impl Reputation {
    /// A peer with `strikes` strikes, each less than `ban` after the previous one, is banned
    /// until `ban` passes without a strike, by `clock`.
    #[must_use]
    pub fn with_clock(strikes: u32, ban: Duration, clock: Clock) -> Self {
        Self {
            strikes,
            ban,
            peers: Mutex::new(HashMap::new()),
            clock,
            persistence: None,
        }
    }

    pub(crate) fn persistent(
        strikes: u32,
        ban: Duration,
        clock: Clock,
        store: &Arc<AbuseStore>,
    ) -> crate::Result<Self> {
        let persistence = store.persistent("reputation");
        let now = clock.instant();
        let wall = persistence::wall_time(&clock, now);
        let mut peers = HashMap::new();
        for (key, saved) in persistence.load_reputation(&clock)? {
            let elapsed =
                u64::try_from(wall.saturating_sub(saved.last_at).max(0)).unwrap_or(u64::MAX);
            let last = now
                .checked_sub(Duration::from_nanos(elapsed))
                .unwrap_or(now);
            peers.insert(key, (saved.strikes, last));
        }
        Ok(Self {
            strikes,
            ban,
            peers: Mutex::new(peers),
            clock,
            persistence: Some(persistence),
        })
    }

    /// Counts a strike; returns true when it bans the peer.
    pub fn strike(&self, peer: &str) -> bool {
        let now = self.clock.instant();
        let mut peers = self.peers.lock().unwrap_or_else(PoisonError::into_inner);
        if peers.len() >= MAX_BUCKETS {
            peers.retain(|_, (_, last)| now.saturating_duration_since(*last) < self.ban);
        }
        let key = self
            .persistence
            .as_ref()
            .map_or_else(|| peer.as_bytes().to_vec(), |saved| saved.hash(peer));
        if !peers.contains_key(&key) && peers.len() >= MAX_BUCKETS {
            return true;
        }
        let (count, last) = peers.entry(key).or_insert((0, now));
        if now.saturating_duration_since(*last) >= self.ban {
            *count = 0;
        }
        (*count, *last) = (count.saturating_add(1), now);
        *count == self.strikes
    }

    /// Whether `peer` is banned now.
    pub fn banned(&self, peer: &str) -> bool {
        let now = self.clock.instant();
        let peers = self.peers.lock().unwrap_or_else(PoisonError::into_inner);
        let key = self
            .persistence
            .as_ref()
            .map_or_else(|| peer.as_bytes().to_vec(), |saved| saved.hash(peer));
        peers.get(&key).is_some_and(|(count, last)| {
            *count >= self.strikes && now.saturating_duration_since(*last) < self.ban
        })
    }
}

impl Drop for Reputation {
    fn drop(&mut self) {
        let Some(persistence) = &self.persistence else {
            return;
        };
        let now = self.clock.instant();
        let peers = self.peers.lock().unwrap_or_else(PoisonError::into_inner);
        let snapshots = peers
            .iter()
            .filter(|(_, (_, last))| now.saturating_duration_since(*last) < self.ban)
            .map(|(key, (strikes, last))| {
                (
                    key.as_slice(),
                    ReputationSnapshot {
                        strikes: *strikes,
                        last_at: persistence::wall_time(&self.clock, *last),
                    },
                )
            })
            .collect::<Vec<_>>();
        if let Err(error) = persistence.save_reputation(&snapshots, self.ban) {
            tracing::warn!(%error, "could not persist reputation budgets");
        }
    }
}

/// Node protocol bytes in and out per second, against `rate` (0 = no limit).
pub struct Traffic {
    rate: u64,
    /// Bytes counted in the current second (Unix time).
    second: Mutex<(u64, u64)>,
    clock: Clock,
    persistence: Option<Persistence>,
}

impl Traffic {
    /// A counter allowing `rate` bytes per second; 0 = no limit.
    #[must_use]
    pub fn new(rate: u64) -> Self {
        Self::with_clock(rate, Clock::system())
    }

    /// [`Self::new`] reading time from `clock`.
    #[must_use]
    pub fn with_clock(rate: u64, clock: Clock) -> Self {
        Self {
            rate,
            second: Mutex::default(),
            clock,
            persistence: None,
        }
    }

    pub(crate) fn persistent(
        rate: u64,
        clock: Clock,
        store: &Arc<AbuseStore>,
        namespace: &'static str,
    ) -> crate::Result<Self> {
        let persistence = store.persistent(namespace);
        let second = persistence.load_traffic(&clock)?.unwrap_or_default();
        Ok(Self {
            rate,
            second: Mutex::new(second),
            clock,
            persistence: Some(persistence),
        })
    }

    /// Counts `bytes` in this second.
    pub fn add(&self, bytes: u64) {
        self.count(bytes);
    }

    /// The share of the byte rate used this second in percent, 0 without a rate.
    // shortcut: fixed one-second window, a burst can straddle two; a token bucket if that matters.
    pub fn second(&self) -> u64 {
        self.count(0)
            .saturating_mul(100)
            .checked_div(self.rate)
            .unwrap_or(0)
    }

    /// Last charged window without advancing the wall-clock window during a test assertion.
    #[cfg(test)]
    pub(crate) fn charged_bytes(&self) -> u64 {
        self.second.lock().unwrap().1
    }

    /// Reserves outgoing bytes only if they fit under `share` percent of the byte rate.
    pub fn try_add(&self, bytes: u64, share: u64) -> bool {
        self.update(bytes, Some(share)).is_some()
    }

    /// Adds `bytes` to this second's count and returns it.
    fn count(&self, bytes: u64) -> u64 {
        self.update(bytes, None).unwrap_or(0)
    }

    fn update(&self, bytes: u64, share: Option<u64>) -> Option<u64> {
        let now = self.clock.unix_secs();
        let mut second = self.second.lock().unwrap_or_else(PoisonError::into_inner);
        if second.0 != now {
            *second = (now, 0);
        }
        let total = second.1.saturating_add(bytes);
        if self.rate != 0
            && share.is_some_and(|share| total > self.rate.saturating_mul(share) / 100)
        {
            return None;
        }
        second.1 = total;
        Some(total)
    }
}

impl Drop for Traffic {
    fn drop(&mut self) {
        let Some(persistence) = &self.persistence else {
            return;
        };
        let second = self.second.lock().unwrap_or_else(PoisonError::into_inner);
        if let Err(error) = persistence.save_traffic(second.0, second.1) {
            tracing::warn!(%error, "could not persist the byte-rate window");
        }
    }
}

/// Test helper: waits until at least half of the current second remains, so the counts a test
/// reads from [`Traffic::second`] do not roll over to the next second halfway.
#[cfg(test)]
pub(crate) fn fresh_second() {
    let into = crate::clock::Clock::system().unix().subsec_millis();
    if into > 500 {
        std::thread::sleep(std::time::Duration::from_millis(u64::from(1000 - into)));
    }
}

/// The process's physical memory as a share of `max` bytes (0 = no limit), measured like
/// libp2p's memory connection limit and sampled at most every 100 ms.
pub struct Memory {
    max: u64,
    sample: Mutex<Option<(Instant, u64)>>,
    clock: Clock,
}

impl Memory {
    /// A sampler against `max` bytes; 0 = no limit.
    #[must_use]
    pub fn new(max: u64) -> Self {
        Self {
            max,
            sample: Mutex::default(),
            clock: Clock::system(),
        }
    }

    /// The share of `max` in percent, 0 without a limit or a measurement.
    pub fn share(&self) -> u64 {
        if self.max == 0 {
            return 0;
        }
        let now = self.clock.instant();
        let mut sample = self.sample.lock().unwrap_or_else(PoisonError::into_inner);
        match *sample {
            Some((at, share))
                if at
                    .checked_add(Duration::from_millis(100))
                    .is_none_or(|end| now < end) =>
            {
                share
            }
            _ => {
                let used = memory_stats::memory_stats().map_or(0, |m| m.physical_mem as u64);
                let share = used.saturating_mul(100).checked_div(self.max).unwrap_or(0);
                *sample = Some((now, share));
                share
            }
        }
    }

    /// Fixes the share for an hour.
    #[cfg(test)]
    ///
    /// # Panics
    ///
    /// Panics if the sample-state lock is poisoned.
    pub fn set(&self, share: u64) {
        let later = self.clock.instant() + Duration::from_secs(3600);
        *self.sample.lock().unwrap() = Some((later, share));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::Manual;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn memory_share_of_the_limit() {
        assert_eq!(Memory::new(0).share(), 0);
        assert!(Memory::new(1).share() > 100, "no measurement");
        assert_eq!(Memory::new(u64::MAX).share(), 0);
    }

    #[test]
    fn memory_sample_expires_exactly_at_its_deadline() {
        let clock = Manual::new();
        let now = clock.clock().instant();
        let memory = Memory {
            max: 1,
            sample: Mutex::new(Some((now, 7))),
            clock: clock.clock(),
        };
        assert_eq!(memory.share(), 7);
        clock.advance(99 * MS);
        assert_eq!(memory.share(), 7);
        clock.advance(MS);
        assert_ne!(memory.share(), 7, "expired sample was reused");
    }

    #[test]
    fn traffic_counts_the_byte_rate() {
        let clock = Manual::new();
        let rate = Traffic::with_clock(1000, clock.clock());
        rate.add(800);

        assert_eq!(rate.second(), 80);
        let repair = Traffic::with_clock(1000, clock.clock());
        assert!(repair.try_add(700, 75));
        assert!(!repair.try_add(51, 75));
        assert!(repair.try_add(50, 75), "failed reservation spent bytes");
        assert_eq!(repair.second(), 75);
        assert!(!repair.try_add(1, 75));
        let unlimited = Traffic::new(0);
        assert!(unlimited.try_add(u64::MAX, 75));
        unlimited.add(u64::MAX);
        assert_eq!(unlimited.second(), 0);
    }

    const RELEASED_ABUSE_DDL: &str = "CREATE TABLE IF NOT EXISTS `meta` (
                     `name` TEXT PRIMARY KEY,
                     `value` BLOB NOT NULL
                 ) WITHOUT ROWID;
                 CREATE TABLE IF NOT EXISTS `buckets` (
                     `namespace` TEXT NOT NULL,
                     `key` BLOB NOT NULL,
                     `available` INTEGER NOT NULL,
                     `refill_at` INTEGER NOT NULL,
                     `expires_at` INTEGER NOT NULL,
                     PRIMARY KEY (`namespace`, `key`)
                 ) WITHOUT ROWID;
                 CREATE INDEX IF NOT EXISTS `buckets_expiry` ON `buckets` (`expires_at`);
                 CREATE TABLE IF NOT EXISTS `reputation` (
                     `namespace` TEXT NOT NULL,
                     `key` BLOB NOT NULL,
                     `strikes` INTEGER NOT NULL,
                     `last_at` INTEGER NOT NULL,
                     `expires_at` INTEGER NOT NULL,
                     PRIMARY KEY (`namespace`, `key`)
                 ) WITHOUT ROWID;
                 CREATE INDEX IF NOT EXISTS `reputation_expiry` ON `reputation` (`expires_at`);
                 CREATE TABLE IF NOT EXISTS `traffic` (
                     `namespace` TEXT PRIMARY KEY,
                     `second` INTEGER NOT NULL,
                     `bytes` INTEGER NOT NULL
                 ) WITHOUT ROWID;";

    #[test]
    fn released_abuse_store_preserves_request_budget_deadlines_without_raw_keys() {
        let dir = dyapp_test_support::test_dir().unwrap();
        // DDL from the v0.0.1 tag (83d448678).
        rusqlite::Connection::open(dir.path().join("abuse.db"))
            .unwrap()
            .execute_batch(RELEASED_ABUSE_DDL)
            .unwrap();
        let clock = Manual::at(100_000);
        {
            let store = AbuseStore::open(dir.path()).unwrap();
            let limiter = PeerRateLimiter::persistent(2, clock.clock(), &store, "test").unwrap();
            assert!(limiter.check_limit("203.0.113.7/24"));
            assert!(limiter.check_limit("203.0.113.7/24"));
            assert!(!limiter.check_limit("203.0.113.7/24"));
        }
        let db = rusqlite::Connection::open(dir.path().join("abuse.db")).unwrap();
        let keys = db
            .prepare("SELECT `key` FROM `buckets`")
            .unwrap()
            .query_map([], |row| row.get::<_, Vec<u8>>(0))
            .unwrap()
            .collect::<std::result::Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0].len(), 32);
        assert_ne!(keys[0], b"203.0.113.7/24");
        drop(db);

        clock.advance(499 * MS);
        {
            let store = AbuseStore::open(dir.path()).unwrap();
            let limiter = PeerRateLimiter::persistent(2, clock.clock(), &store, "test").unwrap();
            assert!(!limiter.check_limit("203.0.113.7/24"), "refilled early");
        }
        clock.advance(MS);
        {
            let store = AbuseStore::open(dir.path()).unwrap();
            let limiter = PeerRateLimiter::persistent(2, clock.clock(), &store, "test").unwrap();
            assert!(limiter.check_limit("203.0.113.7/24"), "deadline was lost");
            assert!(!limiter.check_limit("203.0.113.7/24"));
        }
        clock.advance(Duration::from_secs(1));
        {
            let store = AbuseStore::open(dir.path()).unwrap();
            let limiter = PeerRateLimiter::persistent(2, clock.clock(), &store, "test").unwrap();
            assert!(
                limiter.check_units("203.0.113.7/24", 2),
                "stale budget was kept"
            );
        }
    }

    #[test]
    fn a_forged_unexpired_allowance_fails_closed() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let clock = Manual::at(100_000);
        {
            let store = AbuseStore::open(dir.path()).unwrap();
            let limiter = PeerRateLimiter::persistent(1, clock.clock(), &store, "test").unwrap();
            assert!(limiter.check_limit("client"));
            assert!(!limiter.check_limit("client"));
        }
        rusqlite::Connection::open(dir.path().join("abuse.db"))
            .unwrap()
            .execute("UPDATE `buckets` SET `available` = 99", [])
            .unwrap();
        let store = AbuseStore::open(dir.path()).unwrap();
        let limiter = PeerRateLimiter::persistent(1, clock.clock(), &store, "test").unwrap();
        assert!(
            !limiter.check_limit("client"),
            "forged capacity was accepted"
        );
    }

    #[test]
    fn reputation_restart_preserves_strikes_and_ban_expiry() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let clock = Manual::at(100_000);
        let ban = Duration::from_secs(300);
        {
            let store = AbuseStore::open(dir.path()).unwrap();
            let reputation = Reputation::persistent(2, ban, clock.clock(), &store).unwrap();
            assert!(!reputation.strike("bad"));
        }
        clock.advance(Duration::from_secs(1));
        {
            let store = AbuseStore::open(dir.path()).unwrap();
            let reputation = Reputation::persistent(2, ban, clock.clock(), &store).unwrap();
            assert!(reputation.strike("bad"), "the first strike was lost");
            assert!(reputation.banned("bad"));
        }
        clock.advance(ban.saturating_sub(MS));
        {
            let store = AbuseStore::open(dir.path()).unwrap();
            let reputation = Reputation::persistent(2, ban, clock.clock(), &store).unwrap();
            assert!(reputation.banned("bad"), "the ban expired early");
        }
        clock.advance(MS);
        {
            let store = AbuseStore::open(dir.path()).unwrap();
            let reputation = Reputation::persistent(2, ban, clock.clock(), &store).unwrap();
            assert!(!reputation.banned("bad"), "the ban outlived its deadline");
            assert!(!reputation.strike("bad"), "expired strikes were restored");
        }
    }

    #[test]
    fn traffic_restart_preserves_only_the_current_wall_second() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let clock = Manual::at(100_000);
        {
            let store = AbuseStore::open(dir.path()).unwrap();
            let traffic = Traffic::persistent(1000, clock.clock(), &store, "test").unwrap();
            traffic.add(700);
        }
        {
            let store = AbuseStore::open(dir.path()).unwrap();
            let traffic = Traffic::persistent(1000, clock.clock(), &store, "test").unwrap();
            assert_eq!(traffic.second(), 70);
            assert!(!traffic.try_add(301, 100));
            assert!(traffic.try_add(300, 100));
        }
        clock.advance(Duration::from_secs(1));
        {
            let store = AbuseStore::open(dir.path()).unwrap();
            let traffic = Traffic::persistent(1000, clock.clock(), &store, "test").unwrap();
            assert_eq!(traffic.second(), 0, "a stale byte window was restored");
        }
    }

    #[test]
    fn traffic_window_is_the_wall_second() {
        let clock = Manual::at(100_000);
        let traffic = Traffic::with_clock(1000, clock.clock());
        traffic.add(400);
        clock.advance(999 * MS);
        assert_eq!(traffic.second(), 40, "reset within the second");
        clock.advance(MS);
        assert_eq!(traffic.second(), 0, "kept past the second");
        traffic.add(300);
        clock.set_unix(100_000 - 3 * 3600);
        assert_eq!(traffic.second(), 0, "kept after the clock went back");
        traffic.add(200);
        clock.set_unix(100_000 + 3 * 3600);
        assert_eq!(traffic.second(), 0, "kept after the clock jumped forward");
    }

    #[test]
    fn strikes_ban_until_quiet() {
        let clock = Manual::new();
        let ban = Duration::from_secs(300);
        let almost = Duration::from_millis(299_999);
        let reputation = Reputation::with_clock(2, ban, clock.clock());
        assert!(!reputation.strike("bad"));
        assert!(!reputation.banned("bad"));
        clock.advance(almost);
        assert!(reputation.strike("bad"), "a strike just inside the window");
        assert!(reputation.banned("bad") && !reputation.banned("good"));
        clock.set_unix(0);
        clock.advance(almost);
        assert!(reputation.banned("bad"), "unbanned before the ban passed");
        clock.advance(MS);
        assert!(!reputation.banned("bad"), "banned after the ban passed");
        assert!(!reputation.strike("bad"), "old strikes were kept");
        clock.advance(ban);
        assert!(
            !reputation.strike("bad"),
            "a strike a whole window later counted"
        );
    }

    #[test]
    fn bucket_refills_at_the_quota_rate_on_monotonic_time() {
        let clock = Manual::new();
        let limiter = PeerRateLimiter::with_clock(2, clock.clock());
        assert!(limiter.check_limit("p") && limiter.check_limit("p"));
        assert!(!limiter.check_limit("p"));
        clock.set_unix(0);
        assert!(
            !limiter.check_limit("p"),
            "a wall-clock jump refilled the bucket"
        );
        clock.advance(499 * MS);
        assert!(!limiter.check_limit("p"), "refilled early");
        clock.advance(MS);
        assert!(limiter.check_limit("p"), "not refilled at half a second");
        assert!(!limiter.check_limit("p"));
        clock.advance(Duration::from_secs(3600));
        assert!(limiter.check_units("p", 2), "an idle bucket did not refill");
        assert!(!limiter.check_units("p", 1), "refilled past the burst");
    }

    #[test]
    fn idle_buckets_are_dropped_at_the_cap() {
        let clock = Manual::new();
        let limiter = PeerRateLimiter::with_clock(1, clock.clock());
        assert!(limiter.check_limit("busy"));
        for peer in 1..MAX_BUCKETS {
            assert!(limiter.check_limit(&peer.to_string()));
        }
        assert!(!limiter.check_limit("busy"), "an active bucket was reset");
        clock.advance(Duration::from_secs(1));
        assert!(limiter.check_limit("new"));
        assert_eq!(limiter.get_active_peers(), 1);
    }

    #[test]
    fn idle_buckets_are_dropped_after_a_second_below_the_cap() {
        let clock = Manual::new();
        let limiter = PeerRateLimiter::with_clock(1, clock.clock());
        for peer in 0..3 {
            assert!(limiter.check_limit(&peer.to_string()));
        }
        clock.advance(999 * MS);
        assert!(
            !limiter.check_limit("0"),
            "the bucket was dropped within a second"
        );
        assert_eq!(limiter.get_active_peers(), 3);
        clock.advance(Duration::from_secs(1));
        assert!(limiter.check_limit("new"));
        assert_eq!(limiter.get_active_peers(), 1);
    }

    #[test]
    fn multi_unit_charge_is_atomic_and_requires_capacity() {
        let limiter = PeerRateLimiter::new(5);
        assert!(limiter.check_units("put", 5));
        assert!(!limiter.check_limit("put"));
        assert!(!limiter.check_units("get", 6));
        assert!(limiter.check_units("get", 5), "failed charge spent units");
        assert!(!PeerRateLimiter::new(4).check_units("put", 5));
        assert!(!PeerRateLimiter::new(0).check_limit("put"));
    }

    #[test]
    fn test_rate_limit_creation() {
        let limiter = PeerRateLimiter::new(10);
        assert_eq!(limiter.messages_per_second, 10);
    }

    #[test]
    fn test_rate_limit_allows_messages() {
        let limiter = PeerRateLimiter::new(100);
        assert!(limiter.check_limit("alice"));
    }

    #[test]
    fn test_different_peers_have_separate_limits() {
        let limiter = PeerRateLimiter::new(1);

        assert!(limiter.check_limit("alice"));
        assert!(!limiter.check_limit("alice")); // Alice hits limit

        assert!(limiter.check_limit("bob")); // Bob has fresh limit
    }

    #[test]
    fn test_active_peers_tracking() {
        let limiter = PeerRateLimiter::new(10);

        assert!(limiter.check_limit("alice"));
        assert!(limiter.check_limit("bob"));
        assert!(limiter.check_limit("charlie"));

        assert_eq!(limiter.get_active_peers(), 3);
    }
}
