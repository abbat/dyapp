//! Like, unlike and view events: a replay ledger and the latest like state per direction.

use super::{collect_bounded, Error, Store, MAX_RESULT_ROWS};
use crate::interactions::{Interaction, Kind};
use crate::PreparedEnvelope;
use dyapp_messaging::hlc::{HybridClock, Timestamp};
use dyapp_messaging::mls::Group;
use rusqlite::{params, Connection, OptionalExtension, Transaction};

const DAY_MS: u64 = 86_400_000;
const HLC_KEY: &str = "interaction_hlc";

/// The latest like state in both directions with one peer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Likes {
    /// This profile likes the peer.
    pub ours: bool,
    /// The peer likes this profile.
    pub theirs: bool,
}

/// The like and local pass state shown for one peer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LikeState {
    /// This owner currently likes the peer.
    pub ours: bool,
    /// Both owners currently like each other.
    pub matched: bool,
    /// This owner locally passed on the peer.
    pub passed: bool,
}

impl Likes {
    /// A match is a like in both directions.
    #[must_use]
    pub const fn matched(self) -> bool {
        self.ours && self.theirs
    }
}

impl Store {
    /// Project current like/match and independent local pass state without staging an event.
    ///
    /// # Errors
    /// Returns existing like-ledger or local pass lookup errors.
    pub fn like_state(&self, peer_id: &str) -> Result<LikeState, Error> {
        let likes = self.likes(peer_id)?;
        Ok(LikeState {
            ours: likes.ours,
            matched: likes.matched(),
            passed: self.passed(peer_id)?,
        })
    }

    /// Choose an event without changing the store. The caller encrypts this exact event, then
    /// commits it with the sealed MLS state and prepared outbound writes via [`Self::stage_interaction`].
    /// A disabled or already-sent daily view returns `None`.
    ///
    /// # Errors
    /// Returns self-interaction, blocked-peer, random-source, clock-range,
    /// setting-validation or database errors.
    pub fn draft_interaction(
        &self,
        target: &str,
        kind: Kind,
        wall_ms: u64,
    ) -> Result<Option<Interaction>, Error> {
        let Some(hlc) = self.interaction_clock(target, kind, wall_ms)? else {
            return Ok(None);
        };
        let mut event_id = [0; 16];
        getrandom::fill(&mut event_id).map_err(|_| Error::Random)?;
        Ok(Some(Interaction {
            kind,
            event_id,
            hlc: hlc.into(),
        }))
    }

    /// Read-only preflight for an explicit profile opening before network or key-package IO.
    /// A true result is not authorization: staging rechecks the preference and UTC-day ledger.
    /// Uses the same persisted HLC as event drafting, including when wall time moves backwards.
    ///
    /// # Errors
    /// Returns self-interaction, blocked-peer, clock-range, setting or database errors.
    pub fn profile_view_due_at(&self, target: &str, wall_ms: u64) -> Result<bool, Error> {
        Ok(self
            .interaction_clock(target, Kind::View, wall_ms)?
            .is_some())
    }

    fn interaction_clock(
        &self,
        target: &str,
        kind: Kind,
        wall_ms: u64,
    ) -> Result<Option<Timestamp>, Error> {
        if target == self.owner_peer_id {
            return Err(Error::InteractionConflict);
        }
        if self.blocked(target)? {
            return Err(Error::BlockedPeer);
        }
        if kind == Kind::View && !self.send_profile_views()? {
            return Ok(None);
        }
        let hlc = HybridClock::resume(load_hlc(&self.db)?).now_at(wall_ms);
        if kind == Kind::View && self.viewed_on(&self.owner_peer_id, target, hlc.wall_ms())? {
            return Ok(None);
        }
        Ok(Some(hlc))
    }

    /// Commit an own event and the exact encrypted outbound signal in one transaction. A stale
    /// draft, duplicate daily view or failed outbox write leaves every local state unchanged.
    ///
    /// # Errors
    /// Returns interaction-conflict, blocked-peer, clock-range, setting, outbox
    /// or database errors. The transaction rolls back on failure.
    pub fn stage_interaction(
        &mut self,
        target: &str,
        device: &[u8],
        event: Interaction,
        sealed_device: &[u8],
        writes: &[PreparedEnvelope],
    ) -> Result<(), Error> {
        self.interaction_commit_allowed(target, event, writes)?;
        let tx = self.db.transaction()?;
        Self::stage_interaction_event(&tx, &self.owner_peer_id, target, device, event)?;
        Self::stage_outbound_tx(&tx, None, sealed_device, writes, true)?;
        tx.commit()?;
        Ok(())
    }

    /// Commit a first signal, its new pair catalog and all Welcome/signal writes together.
    pub(crate) fn stage_invite_interaction(
        &mut self,
        group: &Group,
        target: &str,
        device: &[u8],
        event: Interaction,
        sealed_device: &[u8],
        writes: &[PreparedEnvelope],
    ) -> Result<(), Error> {
        if !self.belongs(group, target)? {
            return Err(Error::GroupConflict);
        }
        self.interaction_commit_allowed(target, event, writes)?;
        let tx = self.db.transaction()?;
        Self::stage_interaction_event(&tx, &self.owner_peer_id, target, device, event)?;
        Self::stage_outbound_tx(&tx, Some((group.id(), target)), sealed_device, writes, true)?;
        tx.commit()?;
        Ok(())
    }

    fn interaction_commit_allowed(
        &self,
        target: &str,
        event: Interaction,
        writes: &[PreparedEnvelope],
    ) -> Result<(), Error> {
        if target == self.owner_peer_id
            || writes.is_empty()
            || (event.kind == Kind::View && !self.send_profile_views()?)
        {
            return Err(Error::InteractionConflict);
        }
        if self.blocked(target)? {
            return Err(Error::BlockedPeer);
        }
        Ok(())
    }

    fn stage_interaction_event(
        tx: &Transaction<'_>,
        owner: &str,
        target: &str,
        device: &[u8],
        event: Interaction,
    ) -> Result<(), Error> {
        let hlc = Timestamp::from(event.hlc);
        if hlc <= load_hlc(tx)? {
            return Err(Error::InteractionConflict);
        }
        if event.kind == Kind::View && !record_view(tx, owner, target, hlc)? {
            return Err(Error::InteractionConflict);
        }
        save_hlc(tx, hlc)?;
        Self::apply(tx, owner, owner, target, device, event)?;
        Ok(())
    }

    /// Apply one verified like, unlike or view exactly once. Exactly one of `sender` and `target`
    /// must be this profile. The latest like state per direction is ordered by
    /// `(HLC, device, event ID)`, so an unlike stays a tombstone against an older like.
    /// Returns whether the event became the latest like state; a replay or view returns false.
    ///
    /// # Errors
    /// Returns interaction-conflict, clock-range or database errors.
    pub fn apply_interaction(
        &mut self,
        sender: &str,
        target: &str,
        device: &[u8],
        event: Interaction,
    ) -> Result<bool, Error> {
        let tx = self.db.transaction()?;
        let changed = Self::apply(&tx, &self.owner_peer_id, sender, target, device, event)?;
        tx.commit()?;
        Ok(changed)
    }

    /// Test-only local event helper. Production sends use [`Self::draft_interaction`] and
    /// [`Self::stage_interaction`] so event state and encrypted outbox are committed together.
    #[cfg(test)]
    ///
    /// # Errors
    /// Returns random-source, clock-range, interaction-conflict, setting or database errors.
    pub fn interact(
        &mut self,
        target: &str,
        kind: Kind,
        device: &[u8],
        wall_ms: u64,
    ) -> Result<Option<Interaction>, Error> {
        if kind == Kind::View && !self.send_profile_views()? {
            return Ok(None);
        }
        let mut event_id = [0; 16];
        getrandom::fill(&mut event_id).map_err(|_| Error::Random)?;
        let tx = self.db.transaction()?;
        let hlc = HybridClock::resume(load_hlc(&tx)?).now_at(wall_ms);
        save_hlc(&tx, hlc)?;
        if kind == Kind::View && !record_view(&tx, &self.owner_peer_id, target, hlc)? {
            return Ok(None);
        }
        let event = Interaction {
            kind,
            event_id,
            hlc: hlc.into(),
        };
        let owner = self.owner_peer_id.as_str();
        Self::apply(&tx, owner, owner, target, device, event)?;
        tx.commit()?;
        Ok(Some(event))
    }

    /// Apply an event `sender` sent to this profile from `device` after the 60-second
    /// future-skew guard; a rejected timestamp changes nothing. A view is recorded for its UTC
    /// day whatever the local send setting. Returns what [`Self::apply_interaction`] returns;
    /// an event from a blocked sender is dropped, clock included, and returns false.
    ///
    /// # Errors
    /// Returns future-clock-skew, clock-range, interaction-conflict or database errors.
    pub fn receive_interaction(
        &mut self,
        sender: &str,
        device: &[u8],
        event: Interaction,
        wall_ms: u64,
    ) -> Result<bool, Error> {
        if self.blocked(sender)? {
            return Ok(false);
        }
        let owner = self.owner_peer_id.clone();
        self.observe_interaction(sender, &owner, device, event, wall_ms)
    }

    /// Apply an event another device of this owner sent to `peer`, as if it were made here: an
    /// unlike closes the chat and erases this copy. The same guard applies.
    ///
    /// # Errors
    /// Returns future-clock-skew, clock-range, interaction-conflict or database errors.
    pub fn receive_own_interaction(
        &mut self,
        peer: &str,
        device: &[u8],
        event: Interaction,
        wall_ms: u64,
    ) -> Result<bool, Error> {
        let owner = self.owner_peer_id.clone();
        self.observe_interaction(&owner, peer, device, event, wall_ms)
    }

    fn observe_interaction(
        &mut self,
        sender: &str,
        target: &str,
        device: &[u8],
        event: Interaction,
        wall_ms: u64,
    ) -> Result<bool, Error> {
        let tx = self.db.transaction()?;
        let hlc = Timestamp::from(event.hlc);
        let clock = HybridClock::resume(load_hlc(&tx)?);
        save_hlc(&tx, clock.observe_at(hlc, wall_ms)?)?;
        let changed = Self::apply(&tx, &self.owner_peer_id, sender, target, device, event)?;
        if event.kind == Kind::View {
            record_view(&tx, sender, target, hlc)?;
        }
        tx.commit()?;
        Ok(changed)
    }

    /// Whether `sender` viewed `target` on the UTC day of `wall_ms`.
    ///
    /// # Errors
    /// Returns database errors or [`Error::ClockRange`] if the UTC day cannot be stored.
    pub fn viewed_on(&self, sender: &str, target: &str, wall_ms: u64) -> Result<bool, Error> {
        Ok(self.db.query_row(
            "SELECT EXISTS (SELECT 1 FROM `view_days`
             WHERE `sender` = ?1 AND `target` = ?2 AND `day` = ?3)",
            params![sender, target, utc_day(wall_ms)?],
            |row| row.get(0),
        )?)
    }

    /// Apply one event inside `tx`; see [`Self::apply_interaction`].
    fn apply(
        tx: &Transaction<'_>,
        owner: &str,
        sender: &str,
        target: &str,
        device: &[u8],
        event: Interaction,
    ) -> Result<bool, Error> {
        if (sender == owner) == (target == owner) {
            return Err(Error::InteractionConflict);
        }
        let hlc = i64::try_from(event.hlc).map_err(|_| Error::ClockRange)?;
        if !record_event(tx, sender, target, device, &event)? {
            return Ok(false);
        }
        let liked = match event.kind {
            Kind::Like => true,
            Kind::Unlike => false,
            Kind::View => return Ok(false),
        };
        let peer = if sender == owner { target } else { sender };
        let was_matched = super::conversations::matched(tx, owner, peer)?;
        let changed = tx.execute(
            "INSERT INTO `like_state` (`sender`, `target`, `liked`, `hlc`, `device`, `event_id`)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT (`sender`, `target`) DO UPDATE SET
             `liked` = `excluded`.`liked`, `hlc` = `excluded`.`hlc`, `device` = `excluded`.`device`,
             `event_id` = `excluded`.`event_id`
             WHERE (`excluded`.`hlc`, `excluded`.`device`, `excluded`.`event_id`)
                 > (`like_state`.`hlc`, `like_state`.`device`, `like_state`.`event_id`)",
            params![
                sender,
                target,
                i64::from(liked),
                hlc,
                device,
                event.event_id.as_slice()
            ],
        )?;
        if changed != 0 {
            super::conversations::on_like(tx, owner, peer, was_matched, sender == owner)?;
        }
        Ok(changed != 0)
    }

    /// The latest like state in both directions between this profile and `peer_id`.
    ///
    /// # Errors
    /// Returns database errors if either direction's like state cannot be read.
    pub fn likes(&self, peer_id: &str) -> Result<Likes, Error> {
        let liked = |sender: &str, target: &str| -> Result<bool, Error> {
            let liked: Option<i64> = self
                .db
                .query_row(
                    "SELECT `liked` FROM `like_state` WHERE `sender` = ?1 AND `target` = ?2",
                    params![sender, target],
                    |row| row.get(0),
                )
                .optional()?;
            Ok(liked == Some(1))
        };
        Ok(Likes {
            ours: liked(&self.owner_peer_id, peer_id)?,
            theirs: liked(peer_id, &self.owner_peer_id)?,
        })
    }

    /// The "Liked you" peers: each likes this profile, is not liked back, blocked, passed or in a
    /// closed chat, in Peer ID order.
    ///
    /// # Errors
    /// Returns database errors if querying or decoding the peer list fails.
    pub fn liked_by(&self) -> Result<Vec<String>, Error> {
        let mut query = self.db.prepare(
            "SELECT `theirs`.`sender` FROM `like_state` AS `theirs`
             WHERE `theirs`.`target` = ?1 AND `theirs`.`liked` = 1
             AND NOT EXISTS (SELECT 1 FROM `like_state` AS `ours` WHERE `ours`.`sender` = ?1
                 AND `ours`.`target` = `theirs`.`sender` AND `ours`.`liked` = 1)
             AND NOT EXISTS (SELECT 1 FROM `peers` WHERE `peers`.`peer_id` = `theirs`.`sender`
                 AND `peers`.`blocked` = 1)
             AND NOT EXISTS (SELECT 1 FROM `pass_history` WHERE `peer_id` = `theirs`.`sender`
                 AND `passed` = 1)
             AND NOT EXISTS (SELECT 1 FROM `conversations`
                 WHERE `peer_id` = `theirs`.`sender` AND `state` = 4)
             ORDER BY `theirs`.`sender`",
        )?;
        let rows = query.query_map([&self.owner_peer_id], |row| row.get(0))?;
        collect_bounded(rows, MAX_RESULT_ROWS)
    }

    /// The peers this profile currently passes on, in Peer ID order.
    ///
    /// # Errors
    /// Returns database errors if querying or decoding the peer list fails.
    pub fn passed_peers(&self) -> Result<Vec<String>, Error> {
        let mut query = self.db.prepare(
            "SELECT `peer_id` FROM `pass_history` WHERE `passed` = 1 ORDER BY `peer_id`",
        )?;
        let rows = query.query_map([], |row| row.get(0))?;
        collect_bounded(rows, MAX_RESULT_ROWS)
    }

    /// Set or undo a local pass at the next own clock value. Returns whether the state changed.
    ///
    /// # Errors
    /// Returns clock or database errors from advancing the clock or saving the pass.
    /// Clock advancement commits before the pass write.
    pub fn pass(&mut self, peer_id: &str, passed: bool, wall_ms: u64) -> Result<bool, Error> {
        let at = self.tick(wall_ms)?;
        self.set_pass(peer_id, passed, at)
    }
}

/// The last own or observed private interaction or chat operation HLC; absent means zero.
pub(super) fn load_hlc(db: &Connection) -> Result<Timestamp, Error> {
    let value: Option<(i64, Vec<u8>)> = db
        .query_row(
            "SELECT `format_version`, `value` FROM `settings` WHERE `key` = ?1",
            [HLC_KEY],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    match value {
        None => Ok(Timestamp::default()),
        Some((1, value)) => {
            Ok(u64::from_be_bytes(value.try_into().map_err(|_| Error::InvalidSetting)?).into())
        }
        Some(_) => Err(Error::InvalidSetting),
    }
}

pub(super) fn save_hlc(tx: &Transaction<'_>, hlc: Timestamp) -> Result<(), Error> {
    tx.execute(
        "INSERT INTO `settings` (`key`, `format_version`, `value`) VALUES (?1, 1, ?2)
         ON CONFLICT (`key`) DO UPDATE SET `format_version` = 1, `value` = `excluded`.`value`",
        params![HLC_KEY, u64::from(hlc).to_be_bytes()],
    )?;
    Ok(())
}

fn record_event(
    tx: &Transaction<'_>,
    sender: &str,
    target: &str,
    device: &[u8],
    event: &Interaction,
) -> Result<bool, Error> {
    let payload = event.encode();
    let inserted = tx.execute(
        "INSERT INTO `interaction_ledger` (`sender`, `event_id`, `target`, `device`, `payload`)
         VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (`sender`, `event_id`) DO NOTHING",
        params![
            sender,
            event.event_id.as_slice(),
            target,
            device,
            payload.as_slice()
        ],
    )?;
    if inserted != 0 {
        return Ok(true);
    }
    let same: bool = tx.query_row(
        "SELECT `target` = ?3 AND `device` = ?4 AND `payload` = ?5
         FROM `interaction_ledger` WHERE `sender` = ?1 AND `event_id` = ?2",
        params![
            sender,
            event.event_id.as_slice(),
            target,
            device,
            payload.as_slice()
        ],
        |row| row.get(0),
    )?;
    if same {
        Ok(false)
    } else {
        Err(Error::InteractionConflict)
    }
}

/// Record that `sender` viewed `target` on the UTC day of `hlc`; false if already recorded.
fn record_view(
    tx: &Transaction<'_>,
    sender: &str,
    target: &str,
    hlc: Timestamp,
) -> Result<bool, Error> {
    Ok(tx.execute(
        "INSERT INTO `view_days` (`sender`, `target`, `day`) VALUES (?1, ?2, ?3)
         ON CONFLICT DO NOTHING",
        params![sender, target, utc_day(hlc.wall_ms())?],
    )? != 0)
}

fn utc_day(wall_ms: u64) -> Result<i64, Error> {
    i64::try_from(wall_ms / DAY_MS).map_err(|_| Error::ClockRange)
}

#[cfg(test)]
mod tests {
    use super::{load_hlc, Likes};
    use crate::interactions::{Interaction, Kind};
    use crate::store::{Error, Store};
    use crate::{prepare_put, PreparedEnvelope};
    use dyapp_identity::{Domain, Identity, SignedRecord};
    use dyapp_messaging::hlc::Timestamp;
    use dyapp_p2p_net::proto;
    use prost::Message as _;

    fn event(kind: Kind, id: u8, hlc: u64) -> Interaction {
        Interaction {
            kind,
            event_id: [id; 16],
            hlc,
        }
    }

    fn put(
        store: &mut Store,
        sender: &str,
        target: &str,
        device: &[u8],
        event: Interaction,
    ) -> bool {
        store
            .apply_interaction(sender, target, device, event)
            .unwrap()
    }

    fn assert_like_state(store: &Store, peer: &str, ours: bool, matched: bool, passed: bool) {
        assert_eq!(
            store.like_state(peer).unwrap(),
            super::LikeState {
                ours,
                matched,
                passed,
            }
        );
    }

    fn assert_equal_hlc_ordering(store: &mut Store, a: &str, b: &str) {
        // Equal HLC values tie by device ID, then by event ID.
        assert!(put(store, b, a, b"b2", event(Kind::Like, 5, 30)));
        assert!(!put(store, b, a, b"b0", event(Kind::Unlike, 9, 30)));
        assert!(put(store, b, a, b"b2", event(Kind::Unlike, 6, 30)));
        assert!(!store.likes(b).unwrap().theirs);
        assert!(put(store, b, a, b"b1", event(Kind::Like, 7, 31)));
        assert!(store.likes(b).unwrap().matched());
        assert!(!put(store, b, a, b"b1", event(Kind::View, 8, 99)));
        assert!(store.likes(b).unwrap().matched());
    }

    #[test]
    fn interactions_order_likes_and_derive_matches_across_restart() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let path = test_dir.path().join("client-1.db");
        let alice = Identity::try_generate().unwrap();
        let (a, b) = (alice.peer_id(), Identity::try_generate().unwrap().peer_id());
        let mut store = Store::open(&path, &alice).unwrap();
        assert_like_state(&store, &b, false, false, false);
        assert!(put(&mut store, &a, &b, b"a1", event(Kind::Like, 1, 10)));
        assert_like_state(&store, &b, true, false, false);
        assert!(!store.likes(&b).unwrap().matched());
        assert!(put(&mut store, &b, &a, b"b1", event(Kind::Like, 2, 5)));
        assert!(store.likes(&b).unwrap().matched());
        assert_like_state(&store, &b, true, true, false);
        assert!(store.set_pass(&b, true, Timestamp::new(20, 0)).unwrap());
        assert!(store.likes(&b).unwrap().matched());
        assert_like_state(&store, &b, true, true, true);

        // An unlike that arrives before its older like stays a tombstone, replays included.
        assert!(put(&mut store, &b, &a, b"b1", event(Kind::Unlike, 3, 30)));
        assert!(!put(&mut store, &b, &a, b"b1", event(Kind::Like, 4, 20)));
        assert!(!put(&mut store, &b, &a, b"b1", event(Kind::Like, 4, 20)));
        assert!(!put(&mut store, &b, &a, b"b1", event(Kind::Unlike, 3, 30)));
        assert_eq!(
            store.likes(&b).unwrap(),
            Likes {
                ours: true,
                theirs: false
            }
        );
        drop(store);

        let mut store = Store::open(&path, &alice).unwrap();
        assert!(!store.likes(&b).unwrap().matched());
        assert_like_state(&store, &b, true, false, true);
        assert_equal_hlc_ordering(&mut store, &a, &b);
    }

    #[test]
    fn liked_you_lists_unanswered_likes_of_unblocked_peers() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let alice = Identity::try_generate().unwrap();
        let a = alice.peer_id();
        let mut peers: Vec<_> = (0..3)
            .map(|_| Identity::try_generate().unwrap().peer_id())
            .collect();
        peers.sort();
        let [b, c, d] = &peers[..] else {
            unreachable!()
        };
        let mut store = Store::open(&test_dir.path().join("client-1.db"), &alice).unwrap();
        for (id, peer) in (1..).zip(&peers) {
            put(&mut store, peer, &a, b"p", event(Kind::Like, id, 10));
        }
        assert_eq!(store.liked_by().unwrap(), peers);
        // A like back makes a match, a block hides, an unlike withdraws.
        put(&mut store, &a, b, b"a", event(Kind::Like, 4, 11));
        store.set_blocked(c, true).unwrap();
        assert_eq!(store.liked_by().unwrap(), std::slice::from_ref(d));
        put(&mut store, d, &a, b"p", event(Kind::Unlike, 5, 12));
        assert_eq!(store.liked_by().unwrap(), [] as [std::string::String; 0]);
    }

    #[test]
    fn a_pass_leaves_liked_you_until_it_is_undone() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let alice = Identity::try_generate().unwrap();
        let a = alice.peer_id();
        let b = Identity::try_generate().unwrap().peer_id();
        let mut store = Store::open(&test_dir.path().join("client-1.db"), &alice).unwrap();
        put(&mut store, &b, &a, b"p", event(Kind::Like, 1, 10));
        assert!(store.pass(&b, true, 1_000).unwrap());
        assert_eq!(store.liked_by().unwrap(), [] as [std::string::String; 0]);
        assert_eq!(store.passed_peers().unwrap(), std::slice::from_ref(&b));
        // An undo in the same millisecond still moves forward.
        assert!(store.pass(&b, false, 1_000).unwrap());
        assert_eq!(store.liked_by().unwrap(), std::slice::from_ref(&b));
        assert_eq!(
            store.passed_peers().unwrap(),
            [] as [std::string::String; 0]
        );
    }

    fn conflicting_envelope(write: &PreparedEnvelope) -> PreparedEnvelope {
        let record = SignedRecord::decode(write.as_bytes()).unwrap();
        let mut envelope = proto::Envelope::decode(record.payload.as_slice()).unwrap();
        envelope.ciphertext = vec![9];
        let conflicting = Identity::try_generate()
            .unwrap()
            .sign(Domain::Envelope, envelope.encode_to_vec());
        PreparedEnvelope::from_bytes(conflicting.encode_to_vec()).unwrap()
    }

    fn stage_and_check_interaction_conflicts(
        store: &mut Store,
        bob: &str,
        write: &PreparedEnvelope,
    ) -> crate::interactions::Interaction {
        let first = store
            .draft_interaction(bob, Kind::Like, 1_000)
            .unwrap()
            .unwrap();
        assert!(matches!(
            store.stage_interaction(bob, b"device", first, b"", std::slice::from_ref(write)),
            Err(Error::EmptyMlsState)
        ));
        assert!(!store.likes(bob).unwrap().ours);
        assert!(store.due_outbound(0).unwrap().is_empty());
        assert!(store.sealed_device().unwrap().is_none());
        let retry = store
            .draft_interaction(bob, Kind::Like, 1_000)
            .unwrap()
            .unwrap();
        assert_eq!(retry.hlc, first.hlc);
        store
            .stage_interaction(
                bob,
                b"device",
                retry,
                b"sealed",
                std::slice::from_ref(write),
            )
            .unwrap();
        let unlike = store
            .draft_interaction(bob, Kind::Unlike, 1_000)
            .unwrap()
            .unwrap();
        let conflicting = conflicting_envelope(write);
        assert!(matches!(
            store.stage_interaction(bob, b"device", unlike, b"changed", &[conflicting]),
            Err(Error::OutboxConflict)
        ));
        assert!(store.likes(bob).unwrap().ours);
        assert_eq!(store.sealed_device().unwrap(), Some(b"sealed".to_vec()));
        assert_eq!(
            store
                .draft_interaction(bob, Kind::Unlike, 1_000)
                .unwrap()
                .unwrap()
                .hlc,
            unlike.hlc
        );
        retry
    }

    #[test]
    fn staged_interaction_rolls_back_with_outbox_and_survives_restart() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let path = test_dir.path().join("client-1.db");
        let alice = Identity::try_generate().unwrap();
        let bob = Identity::try_generate().unwrap().peer_id();
        let mut store = Store::open(&path, &alice).unwrap();
        let write = prepare_put(&[7; 32], vec![5]).unwrap();
        let retry = stage_and_check_interaction_conflicts(&mut store, &bob, &write);
        drop(store);

        let mut store = Store::open(&path, &alice).unwrap();
        assert!(store.likes(&bob).unwrap().ours);
        assert_eq!(store.sealed_device().unwrap(), Some(b"sealed".to_vec()));
        assert_eq!(
            store.due_outbound(0).unwrap()[0].as_bytes(),
            write.as_bytes()
        );
        assert!(
            store
                .draft_interaction(&bob, Kind::Like, 1_000)
                .unwrap()
                .unwrap()
                .hlc
                > retry.hlc
        );
        assert!(matches!(
            store.stage_interaction(&bob, b"device", retry, b"sealed", &[write]),
            Err(Error::InteractionConflict)
        ));
    }

    #[test]
    fn conflicting_or_foreign_interactions_change_nothing() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let alice = Identity::try_generate().unwrap();
        let (a, b, c) = (
            alice.peer_id(),
            Identity::try_generate().unwrap().peer_id(),
            Identity::try_generate().unwrap().peer_id(),
        );
        let mut store = Store::open(&test_dir.path().join("client-1.db"), &alice).unwrap();
        assert!(put(&mut store, &b, &a, b"b1", event(Kind::Like, 1, 10)));
        for (sender, target, device, kind) in [
            (b.as_str(), a.as_str(), b"b1", Kind::Unlike),
            (b.as_str(), a.as_str(), b"b2", Kind::Like),
            (b.as_str(), c.as_str(), b"b1", Kind::Like),
        ] {
            assert!(matches!(
                store.apply_interaction(sender, target, device, event(kind, 1, 10)),
                Err(Error::InteractionConflict)
            ));
        }
        for (sender, target) in [(&b, &c), (&a, &a)] {
            assert!(matches!(
                store.apply_interaction(sender, target, b"x1", event(Kind::Like, 2, 50)),
                Err(Error::InteractionConflict)
            ));
        }
        assert!(matches!(
            store.apply_interaction(&b, &a, b"b1", event(Kind::Unlike, 3, u64::MAX)),
            Err(Error::ClockRange)
        ));
        assert!(store.likes(&b).unwrap().theirs);
        assert!(!store.likes(&c).unwrap().theirs);
    }

    #[test]
    fn devices_converge_on_the_same_events_in_any_order() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let alice = Identity::try_generate().unwrap();
        let (a, b) = (alice.peer_id(), Identity::try_generate().unwrap().peer_id());
        let events = [
            (&b, &a, b"b1", event(Kind::Like, 1, 10)),
            (&b, &a, b"b2", event(Kind::Unlike, 2, 10)),
            (&a, &b, b"a1", event(Kind::Like, 3, 12)),
            (&a, &b, b"a2", event(Kind::Unlike, 4, 11)),
            (&b, &a, b"b1", event(Kind::Like, 5, 9)),
        ];
        let mut results = Vec::new();
        for order in [[0, 1, 2, 3, 4], [4, 3, 2, 1, 0], [2, 4, 0, 3, 1]] {
            let mut store = Store::open(&test_dir.path().join("client-1.db"), &alice).unwrap();
            for index in order {
                let (sender, target, device, event) = events[index];
                put(&mut store, sender, target, device, event);
            }
            results.push(store.likes(&b).unwrap());
        }
        assert!(results.iter().all(|likes| *likes
            == Likes {
                ours: true,
                theirs: false
            }));
    }

    fn hlc(wall_ms: u64, counter: u16) -> u64 {
        Timestamp::new(wall_ms, counter).into()
    }

    fn own(store: &mut Store, target: &str, kind: Kind, wall_ms: u64) -> Option<Interaction> {
        store.interact(target, kind, b"a1", wall_ms).unwrap()
    }

    #[test]
    fn own_clock_survives_restart_and_skewed_events_change_nothing() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let path = test_dir.path().join("client-1.db");
        let alice = Identity::try_generate().unwrap();
        let b = Identity::try_generate().unwrap().peer_id();
        let mut store = Store::open(&path, &alice).unwrap();
        let like = own(&mut store, &b, Kind::Like, 1_000).unwrap();
        assert_eq!(like.hlc, hlc(1_000, 0));
        drop(store);

        let mut store = Store::open(&path, &alice).unwrap();
        let unlike = own(&mut store, &b, Kind::Unlike, 500).unwrap();
        assert_eq!(unlike.hlc, hlc(1_000, 1));
        assert_ne!(unlike.event_id, like.event_id);
        assert!(!store.likes(&b).unwrap().ours);

        let ahead = event(Kind::Like, 1, hlc(61_001, 0));
        assert!(matches!(
            store.receive_interaction(&b, b"b1", ahead, 1_000),
            Err(Error::ClockSkew(_))
        ));
        assert!(!store.likes(&b).unwrap().theirs);
        assert_eq!(
            own(&mut store, &b, Kind::Like, 1_000).unwrap().hlc,
            hlc(1_000, 2)
        );

        let near = event(Kind::Like, 1, hlc(61_000, 0));
        assert!(store.receive_interaction(&b, b"b1", near, 1_000).unwrap());
        assert!(store.likes(&b).unwrap().matched());
        assert_eq!(
            own(&mut store, &b, Kind::Like, 2_000).unwrap().hlc,
            hlc(61_000, 2)
        );
    }

    #[test]
    fn blocked_peer_cannot_receive_new_interactions_or_outbox_writes() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let alice = Identity::try_generate().unwrap();
        let bob = Identity::try_generate().unwrap().peer_id();
        let mut store = Store::open(&test_dir.path().join("client-1.db"), &alice).unwrap();
        let draft = store
            .draft_interaction(&bob, Kind::Like, 1_000)
            .unwrap()
            .unwrap();
        let write = prepare_put(&[7; 32], vec![5]).unwrap();
        store.set_blocked(&bob, true).unwrap();
        for kind in [Kind::Like, Kind::Unlike, Kind::View] {
            assert!(matches!(
                store.draft_interaction(&bob, kind, 1_000),
                Err(Error::BlockedPeer)
            ));
        }
        assert!(matches!(
            store.stage_interaction(&bob, b"device", draft, b"sealed", &[write]),
            Err(Error::BlockedPeer)
        ));
        assert_eq!(store.likes(&bob).unwrap(), Likes::default());
        assert!(store.due_outbound(0).unwrap().is_empty());
        assert!(store.sealed_device().unwrap().is_none());
        store.set_blocked(&bob, false).unwrap();
        assert!(store
            .draft_interaction(&bob, Kind::Like, 1_000)
            .unwrap()
            .is_some());
    }

    #[test]
    fn a_blocked_sender_changes_nothing() {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let alice = Identity::try_generate().unwrap();
        let (a, b) = (alice.peer_id(), Identity::try_generate().unwrap().peer_id());
        let mut store = Store::open(&test_dir.path().join("client-1.db"), &alice).unwrap();
        store.set_blocked(&b, true).unwrap();
        let like = event(Kind::Like, 1, hlc(5_000, 0));
        assert!(!store.receive_interaction(&b, b"b1", like, 5_000).unwrap());
        let view = event(Kind::View, 2, hlc(5_000, 0));
        assert!(!store.receive_interaction(&b, b"b1", view, 5_000).unwrap());
        assert_eq!(store.likes(&b).unwrap(), Likes::default());
        assert!(!store.viewed_on(&b, &a, 5_000).unwrap());
        assert_eq!(
            own(&mut store, &b, Kind::Like, 1_000).unwrap().hlc,
            hlc(1_000, 0)
        );
        store.set_blocked(&b, false).unwrap();
        assert!(store.receive_interaction(&b, b"b1", like, 5_000).unwrap());
    }

    fn assert_readonly_view_clock(store: &Store, a: &str, b: &str, day: u64) {
        let before = load_hlc(&store.db).unwrap();
        for _ in 0..3 {
            assert!(store.profile_view_due_at(b, day).unwrap());
        }
        assert_eq!(load_hlc(&store.db).unwrap(), before);
        assert!(!store.viewed_on(a, b, day).unwrap());
    }

    fn assert_view_day_boundaries(store: &mut Store, b: &str, c: &str, day: u64) {
        assert!(own(store, b, Kind::View, day).is_some());
        assert!(!store.profile_view_due_at(b, 2 * day - 1).unwrap());
        assert!(store.profile_view_due_at(b, 2 * day).unwrap());
        assert!(store.profile_view_due_at(c, 2 * day - 1).unwrap());
        assert_eq!(own(store, b, Kind::View, 2 * day - 1), None);
        assert!(own(store, c, Kind::View, 2 * day - 1).is_some());
        assert!(own(store, b, Kind::View, 2 * day).is_some());
    }

    fn assert_view_clock_rollback(store: &mut Store, a: &str, b: &str, c: &str, day: u64) {
        // A backwards wall clock must use the persisted HLC, just like actual drafting.
        assert!(!store.profile_view_due_at(b, day).unwrap());
        assert!(store.profile_view_due_at(c, day).unwrap());
        assert!(store.profile_view_due_at(a, day).is_err());
        store.set_blocked(c, true).unwrap();
        assert!(store.profile_view_due_at(c, day).is_err());
        assert!(store.viewed_on(a, b, day).unwrap());
        assert!(store.viewed_on(a, b, 2 * day).unwrap());
        assert_eq!(store.likes(b).unwrap(), Likes::default());
    }

    #[test]
    fn views_are_sent_once_per_peer_per_utc_day_and_always_received() {
        const DAY: u64 = 86_400_000;
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let alice = Identity::try_generate().unwrap();
        let (a, b, c) = (
            alice.peer_id(),
            Identity::try_generate().unwrap().peer_id(),
            Identity::try_generate().unwrap().peer_id(),
        );
        let mut store = Store::open(&test_dir.path().join("client-1.db"), &alice).unwrap();
        assert!(!store.profile_view_due_at(&b, DAY).unwrap());
        assert_eq!(own(&mut store, &b, Kind::View, DAY), None);
        assert!(!store.viewed_on(&a, &b, DAY).unwrap());

        store.set_send_profile_views(true).unwrap();
        assert_readonly_view_clock(&store, &a, &b, DAY);
        assert_view_day_boundaries(&mut store, &b, &c, DAY);
        assert_view_clock_rollback(&mut store, &a, &b, &c, DAY);

        store.set_send_profile_views(false).unwrap();
        assert!(!store.profile_view_due_at(&b, 3 * DAY).unwrap());
        let view = event(Kind::View, 1, hlc(3 * DAY, 0));
        assert!(!store.receive_interaction(&b, b"b1", view, 3 * DAY).unwrap());
        assert!(!store.receive_interaction(&b, b"b1", view, 3 * DAY).unwrap());
        assert!(store.viewed_on(&b, &a, 3 * DAY).unwrap());
        assert!(!store.viewed_on(&b, &a, 2 * DAY).unwrap());
    }
}
