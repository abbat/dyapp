//! Fair queues for store and search work run off the swarm loop.

use libp2p::PeerId;
use std::collections::{HashMap, HashSet, VecDeque};

/// Store calls running at once; each store keeps one SQLite connection behind a mutex, so more
/// would only wait on it.
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub const STORE_WORKERS: usize = 4;
/// Requests a peer may have waiting; past it the request is dropped and the client retries.
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub const PEER_QUEUE: usize = 16;

/// Jobs per peer, run one at a time per peer and round robin between peers, so one peer
/// cannot hold every worker and its replies keep their order.
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub struct FairQueue<T> {
    queues: HashMap<PeerId, VecDeque<T>>,
    /// Peers with waiting jobs and none running, in turn order.
    ready: VecDeque<PeerId>,
    running: HashSet<PeerId>,
}

impl<T> Default for FairQueue<T> {
    fn default() -> Self {
        Self {
            queues: HashMap::new(),
            ready: VecDeque::new(),
            running: HashSet::new(),
        }
    }
}

impl<T> FairQueue<T> {
    /// Queues a job; gives it back when the peer already has [`PEER_QUEUE`] waiting.
    #[expect(unreachable_pub, reason = "Retained module API visibility")]
    pub fn push(&mut self, peer: PeerId, job: T) -> Result<(), T> {
        let queue = self.queues.entry(peer).or_default();
        if queue.len() >= PEER_QUEUE {
            return Err(job);
        }
        queue.push_back(job);
        if queue.len() == 1 && !self.running.contains(&peer) {
            self.ready.push_back(peer);
        }
        Ok(())
    }

    /// The next job to run while fewer than [`STORE_WORKERS`] are running.
    #[expect(unreachable_pub, reason = "Retained module API visibility")]
    pub fn next(&mut self) -> Option<(PeerId, T)> {
        if self.running.len() >= STORE_WORKERS {
            return None;
        }
        let peer = self.ready.pop_front()?;
        let queue = self.queues.get_mut(&peer)?;
        let job = queue.pop_front()?;
        if queue.is_empty() {
            self.queues.remove(&peer);
        }
        self.running.insert(peer);
        Some((peer, job))
    }

    /// Marks the peer's running job done; its next job waits for its turn.
    #[expect(unreachable_pub, reason = "Retained module API visibility")]
    pub fn done(&mut self, peer: PeerId) {
        if self.running.remove(&peer) && self.queues.contains_key(&peer) {
            self.ready.push_back(peer);
        }
    }
}

/// Index reads waiting per IP group: one /24 or /48 cannot fill a lane.
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub const PER_GROUP: usize = 4;
/// Index reads waiting in all, including search-node traffic.
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub const QUEUED: usize = 256;
const NEWCOMER_QUEUE: usize = 64;
const ESTABLISHED_QUEUE: usize = 192;
const HISTORY_RETENTION: std::time::Duration = std::time::Duration::from_hours(24);
const MAX_HISTORY: usize = 10_000;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct Worker {
    group: String,
    peer: String,
}

struct History {
    work: u32,
    seen: std::time::Instant,
}

fn valid_work(history: &HashMap<String, History>, key: &str, now: std::time::Instant) -> u32 {
    history.get(key).map_or(0, |entry| {
        if now.saturating_duration_since(entry.seen) >= HISTORY_RETENTION {
            0
        } else {
            entry.work
        }
    })
}

fn remember_valid(history: &mut HashMap<String, History>, key: &str, now: std::time::Instant) {
    if history.len() >= MAX_HISTORY {
        history.retain(|_, entry| now.saturating_duration_since(entry.seen) < HISTORY_RETENTION);
        if !history.contains_key(key) && history.len() >= MAX_HISTORY {
            return;
        }
    }
    let work = valid_work(history, key, now);
    history.insert(
        key.to_owned(),
        History {
            work: work.saturating_add(1).min(4),
            seen: now,
        },
    );
}

fn established_weight(
    peers: &HashMap<String, History>,
    groups: &HashMap<String, History>,
    worker: &Worker,
    now: std::time::Instant,
) -> u32 {
    valid_work(peers, &worker.peer, now)
        .clamp(1, 4)
        .min(valid_work(groups, &worker.group, now).clamp(1, 4))
}

struct Lane<T> {
    queues: HashMap<Worker, VecDeque<T>>,
    turn: VecDeque<Worker>,
    served: u32,
    len: usize,
}

impl<T> Default for Lane<T> {
    fn default() -> Self {
        Self {
            queues: HashMap::new(),
            turn: VecDeque::new(),
            served: 0,
            len: 0,
        }
    }
}

impl<T> Lane<T> {
    fn push(&mut self, worker: Worker, item: T) {
        let queue = self.queues.entry(worker.clone()).or_default();
        if queue.is_empty() {
            self.turn.push_back(worker);
        }
        queue.push_back(item);
        self.len = self.len.saturating_add(1);
    }

    fn pop(&mut self, weight: impl Fn(&Worker) -> u32) -> Option<(T, Worker)> {
        let worker = self.turn.front()?.clone();
        let queue = self.queues.get_mut(&worker)?;
        let item = queue.pop_front()?;
        self.len = self.len.saturating_sub(1);
        let empty = queue.is_empty();
        if empty {
            self.queues.remove(&worker);
        }
        self.served = self.served.saturating_add(1);
        if empty || self.served >= weight(&worker) {
            self.turn.pop_front();
            if !empty {
                self.turn.push_back(worker.clone());
            }
            self.served = 0;
        }
        Some((item, worker))
    }
}

/// Search peers first; clients use 64 newcomer and 192 established slots. Every fourth client
/// pop reserves a newcomer slot when one waits, and established peers use valid-work weights 1–4.
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub struct GroupQueue<T> {
    peers: VecDeque<T>,
    newcomers: Lane<T>,
    established: Lane<T>,
    groups: HashMap<String, usize>,
    peer_work: HashMap<String, History>,
    group_work: HashMap<String, History>,
    len: usize,
    pops: u64,
}

impl<T> Default for GroupQueue<T> {
    fn default() -> Self {
        Self {
            peers: VecDeque::new(),
            newcomers: Lane::default(),
            established: Lane::default(),
            groups: HashMap::new(),
            peer_work: HashMap::new(),
            group_work: HashMap::new(),
            len: 0,
            pops: 0,
        }
    }
}

impl<T> GroupQueue<T> {
    /// Queues an item; `group = None` is a search peer, limited by [`QUEUED`] only. Gives the
    /// item back when its group or lane is full. A peer without valid work in the last day is a
    /// newcomer; queue classification is fixed at arrival so items never migrate between lanes.
    #[expect(unreachable_pub, reason = "Retained module API visibility")]
    pub fn push(
        &mut self,
        group: Option<&str>,
        peer: &str,
        item: T,
        now: std::time::Instant,
    ) -> Result<(), T> {
        if self.len >= QUEUED {
            return Err(item);
        }
        let Some(group) = group else {
            self.peers.push_back(item);
            self.len = self.len.saturating_add(1);
            return Ok(());
        };
        if self.groups.get(group).copied().unwrap_or(0) >= PER_GROUP {
            return Err(item);
        }
        let newcomer = valid_work(&self.peer_work, peer, now) == 0;
        let lane_len = if newcomer {
            self.newcomers.len
        } else {
            self.established.len
        };
        if lane_len
            >= if newcomer {
                NEWCOMER_QUEUE
            } else {
                ESTABLISHED_QUEUE
            }
        {
            return Err(item);
        }
        let worker = Worker {
            group: group.to_owned(),
            peer: peer.to_owned(),
        };
        if newcomer {
            self.newcomers.push(worker, item);
        } else {
            self.established.push(worker, item);
        }
        let count = self.groups.entry(group.to_owned()).or_default();
        *count = count.saturating_add(1);
        self.len = self.len.saturating_add(1);
        Ok(())
    }

    fn pop_client(&mut self, now: std::time::Instant) -> Option<(T, Worker)> {
        let established = |queue: &mut Lane<T>| {
            queue.pop(|worker| established_weight(&self.peer_work, &self.group_work, worker, now))
        };
        if self.pops % 4 == 3 {
            self.newcomers
                .pop(|_| 1)
                .or_else(|| established(&mut self.established))
        } else {
            established(&mut self.established).or_else(|| self.newcomers.pop(|_| 1))
        }
    }

    #[expect(unreachable_pub, reason = "Retained module API visibility")]
    pub fn pop(&mut self, now: std::time::Instant) -> Option<T> {
        if let Some(item) = self.peers.pop_front() {
            self.len = self.len.saturating_sub(1);
            return Some(item);
        }
        let (item, worker) = self.pop_client(now)?;
        if let Some(count) = self.groups.get_mut(&worker.group) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                self.groups.remove(&worker.group);
            }
        }
        self.len = self.len.saturating_sub(1);
        self.pops = self.pops.saturating_add(1);
        Some(item)
    }

    /// Records one successfully completed client query; search-node traffic is excluded.
    #[expect(unreachable_pub, reason = "Retained module API visibility")]
    pub fn record_valid(&mut self, group: Option<&str>, peer: &str, now: std::time::Instant) {
        let Some(group) = group else { return };
        remember_valid(&mut self.peer_work, peer, now);
        remember_valid(&mut self.group_work, group, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quiet_group_is_served_among_the_first() {
        let now = std::time::Instant::now();
        let mut queue = GroupQueue::default();
        for n in 0..PER_GROUP {
            queue.push(Some("a"), "a", ("a", n), now).unwrap();
        }
        for n in PER_GROUP..50 {
            assert!(queue.push(Some("a"), "a", ("a", n), now).is_err());
        }
        queue.push(Some("b"), "b", ("b", 0), now).unwrap();
        let first: Vec<_> = (0..2).map(|_| queue.pop(now).unwrap().0).collect();
        assert!(first.contains(&"b"));
        // Each peer keeps its own order.
        assert_eq!(queue.pop(now), Some(("a", 1)));
    }

    #[test]
    fn lane_caps_bound_the_total_and_search_peers_stay_first() {
        let now = std::time::Instant::now();
        let mut queue = GroupQueue::default();
        for n in 0..NEWCOMER_QUEUE {
            let key = n.to_string();
            queue.push(Some(&key), &key, n, now).unwrap();
        }
        assert!(queue.push(Some("extra"), "extra", 999, now).is_err());
        for n in 0..ESTABLISHED_QUEUE {
            let key = format!("e{n}");
            queue.record_valid(Some(&key), &key, now);
            queue.push(Some(&key), &key, n, now).unwrap();
        }
        queue.record_valid(Some("full"), "full", now);
        assert!(queue.push(Some("full"), "full", 999, now).is_err());
        assert!(queue.push(None, "sync", 99, now).is_err());
        assert_eq!(queue.pop(now), Some(0));
        queue.push(None, "sync", 99, now).unwrap();
        assert_eq!(queue.pop(now), Some(99));
        let mut left = 0;
        while queue.pop(now).is_some() {
            left += 1;
        }
        assert_eq!(left, QUEUED - 1);
        queue.push(Some("extra"), "extra", 999, now).unwrap();
        assert_eq!(queue.pop(now), Some(999));
        queue.record_valid(Some("full"), "full", now);
        queue.push(Some("full"), "full", 777, now).unwrap();
        assert_eq!(queue.pop(now), Some(777));
    }

    #[test]
    fn newcomers_get_every_fourth_slot_without_wasting_empty_slots() {
        let now = std::time::Instant::now();
        let mut queue = GroupQueue::default();
        queue.record_valid(Some("e"), "e", now);
        for n in 0..4 {
            queue.push(Some("e"), "e", ("e", n), now).unwrap();
            queue.push(Some("n"), "n", ("n", n), now).unwrap();
        }
        let served: Vec<_> = (0..8).map(|_| queue.pop(now).unwrap()).collect();
        assert_eq!(
            served,
            [
                ("e", 0),
                ("e", 1),
                ("e", 2),
                ("n", 0),
                ("e", 3),
                ("n", 1),
                ("n", 2),
                ("n", 3)
            ]
        );
        for n in 0..4 {
            queue.push(Some("e"), "e", ("e", n), now).unwrap();
        }
        let established: Vec<_> = (0..4).map(|_| queue.pop(now).unwrap()).collect();
        assert_eq!(established, [("e", 0), ("e", 1), ("e", 2), ("e", 3)]);
    }

    #[test]
    fn valid_work_weights_are_bounded_and_expire_after_a_day() {
        let now = std::time::Instant::now();
        let mut queue = GroupQueue::default();
        for _ in 0..100 {
            queue.record_valid(Some("a"), "a", now);
        }
        queue.record_valid(Some("b"), "b", now);
        for n in 0..4 {
            queue.push(Some("a"), "a", ("a", n), now).unwrap();
            queue.push(Some("b"), "b", ("b", n), now).unwrap();
        }
        let served: Vec<_> = (0..5).map(|_| queue.pop(now).unwrap()).collect();
        assert_eq!(served, [("a", 0), ("a", 1), ("a", 2), ("a", 3), ("b", 0)]);
        let later = now + HISTORY_RETENTION;
        assert_eq!(valid_work(&queue.peer_work, "a", later), 0);
        queue.push(Some("a"), "a", ("new", 0), later).unwrap();
        assert_eq!(queue.newcomers.len, 1);
    }

    #[test]
    fn a_group_without_valid_work_caps_an_established_peer() {
        let now = std::time::Instant::now();
        let mut queue = GroupQueue::default();
        for _ in 0..4 {
            queue.record_valid(Some("old"), "mobile", now);
            queue.record_valid(Some("c"), "c", now);
        }
        for n in 0..4 {
            queue.push(Some("new"), "mobile", ("m", n), now).unwrap();
            queue.push(Some("c"), "c", ("c", n), now).unwrap();
        }
        let served: Vec<_> = (0..5).map(|_| queue.pop(now).unwrap()).collect();
        assert_eq!(served, [("m", 0), ("c", 0), ("c", 1), ("c", 2), ("c", 3)]);
    }

    #[test]
    fn adversarial_schedule_is_repeatable_and_newcomers_survive_stockpiling() {
        let now = std::time::Instant::now();
        let run = || {
            let mut queue = GroupQueue::default();
            for n in 0..8 {
                let peer = format!("stock{n}");
                for _ in 0..100 {
                    queue.record_valid(Some(&peer), &peer, now);
                }
            }
            for n in 0..8 {
                let established = format!("e{n}");
                let newcomer = format!("n{n}");
                queue
                    .push(Some(&established), &established, ("e", n), now)
                    .unwrap();
                queue
                    .push(Some(&newcomer), &newcomer, ("n", n), now)
                    .unwrap();
            }
            (0..16).map(|_| queue.pop(now).unwrap()).collect::<Vec<_>>()
        };
        let first = run();
        assert_eq!(first, run());
        assert_eq!(
            first,
            [
                ("e", 0),
                ("e", 1),
                ("e", 2),
                ("n", 0),
                ("e", 3),
                ("e", 4),
                ("e", 5),
                ("n", 1),
                ("e", 6),
                ("e", 7),
                ("n", 2),
                ("n", 3),
                ("n", 4),
                ("n", 5),
                ("n", 6),
                ("n", 7),
            ]
        );
    }

    #[test]
    fn oscillating_valid_history_stays_bounded_and_never_bans_a_peer() {
        let now = std::time::Instant::now();
        let mut queue = GroupQueue::default();
        for round in 0..8_u32 {
            queue.push(Some("g"), "p", round, now).unwrap();
            assert_eq!(queue.pop(now), Some(round));
            if round % 2 == 0 {
                queue.record_valid(Some("g"), "p", now);
            }
            assert_eq!(valid_work(&queue.peer_work, "p", now), round / 2 + 1);
        }
        assert_eq!(valid_work(&queue.peer_work, "p", now), 4);
        let later = now + HISTORY_RETENTION;
        queue.push(Some("g"), "p", 99, later).unwrap();
        assert_eq!(queue.newcomers.len, 1);
        assert_eq!(queue.pop(later), Some(99));
    }

    #[test]
    fn wall_clock_jumps_do_not_refresh_or_expire_valid_work_early() {
        let clock = crate::clock::Manual::new();
        let now = clock.clock().instant();
        let mut queue = GroupQueue::default();
        for _ in 0..4 {
            queue.record_valid(Some("group"), "peer", now);
        }
        clock.set_unix(0);
        assert_eq!(valid_work(&queue.peer_work, "peer", now), 4);
        assert_eq!(valid_work(&queue.group_work, "group", now), 4);
        clock.set_unix(1);
        assert_eq!(valid_work(&queue.peer_work, "peer", now), 4);
        clock.advance(HISTORY_RETENTION);
        let expired = clock.clock().instant();
        assert_eq!(valid_work(&queue.peer_work, "peer", expired), 0);
        assert_eq!(valid_work(&queue.group_work, "group", expired), 0);
        queue.push(Some("group"), "peer", 1, expired).unwrap();
        assert_eq!(queue.newcomers.len, 1);
    }

    #[test]
    fn valid_work_history_is_bounded() {
        let now = std::time::Instant::now();
        let mut queue = GroupQueue::<()>::default();
        for n in 0..=MAX_HISTORY {
            let key = n.to_string();
            queue.record_valid(Some(&key), &key, now);
        }
        assert!(queue.peer_work.len() <= MAX_HISTORY);
        assert!(queue.group_work.len() <= MAX_HISTORY);
    }

    #[test]
    fn one_peer_cannot_take_every_worker_and_keeps_its_order() {
        let mut queue = FairQueue::default();
        let (flood, other) = (PeerId::random(), PeerId::random());
        for n in 0..PEER_QUEUE {
            queue.push(flood, n).unwrap();
        }
        assert_eq!(queue.push(flood, 99), Err(99));
        queue.push(other, 100).unwrap();
        assert_eq!(queue.next(), Some((flood, 0)));
        // The flooding peer waits for its running job; the other peer is served at once.
        assert_eq!(queue.next(), Some((other, 100)));
        assert_eq!(queue.next(), None);
        queue.done(flood);
        assert_eq!(queue.next(), Some((flood, 1)));
        assert_eq!(queue.queues[&flood].len(), PEER_QUEUE - 2);
    }

    #[test]
    fn at_most_store_workers_run() {
        let mut queue = FairQueue::default();
        let peers: Vec<PeerId> = (0..=STORE_WORKERS).map(|_| PeerId::random()).collect();
        for peer in &peers {
            queue.push(*peer, ()).unwrap();
        }
        let running: Vec<_> = std::iter::from_fn(|| queue.next()).collect();
        assert_eq!(running.len(), STORE_WORKERS);
        queue.done(running[0].0);
        assert_eq!(queue.next(), Some((peers[STORE_WORKERS], ())));
    }
}
