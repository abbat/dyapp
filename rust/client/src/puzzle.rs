use crate::{cancellation::Cancellation, Error, Node};
use dyapp_p2p_net::proto::{self, search_request, Status};
use std::sync::Arc;
use std::time::{Duration, Instant};

const ROTATE: Duration = Duration::from_mins(1);
const PREVIOUS_WINDOW: Duration = Duration::from_mins(2);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Generation {
    Current,
    Previous,
}

#[derive(Clone, Debug)]
struct Challenge {
    id: [u8; 16],
    seen: Instant,
    next_nonce: u64,
}

impl Challenge {
    fn new(id: [u8; 16], seen: Instant) -> Self {
        Self {
            id,
            seen,
            next_nonce: 0,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Hints {
    current: Option<Challenge>,
    previous: Option<Challenge>,
}

impl Hints {
    pub(crate) fn admit(&mut self, hint: &[u8], now: Instant) -> Result<Generation, &'static str> {
        let id: [u8; 16] = hint.try_into().map_err(|_| "bad puzzle challenge")?;
        let Some(current) = &self.current else {
            self.current = Some(Challenge::new(id, now));
            return Ok(Generation::Current);
        };
        let age = now.saturating_duration_since(current.seen);
        if current.id == id {
            return if age < ROTATE {
                Ok(Generation::Current)
            } else {
                Err("stale puzzle challenge")
            };
        }
        if let Some(previous) = &self.previous {
            if previous.id == id {
                let age = now.saturating_duration_since(previous.seen);
                return if age < PREVIOUS_WINDOW {
                    Ok(Generation::Previous)
                } else {
                    Err("stale puzzle challenge")
                };
            }
        }
        if age < ROTATE {
            return Err("future puzzle challenge");
        }
        self.previous = self.current.take();
        self.current = Some(Challenge::new(id, now));
        Ok(Generation::Current)
    }

    pub(crate) fn next_nonce(
        &mut self,
        generation: Generation,
    ) -> Result<([u8; 16], u64), &'static str> {
        let challenge = match generation {
            Generation::Current => &mut self.current,
            Generation::Previous => &mut self.previous,
        }
        .as_mut()
        .ok_or("bad puzzle challenge")?;
        let nonce = challenge.next_nonce;
        challenge.next_nonce = nonce.checked_add(1).ok_or("puzzle nonce exhausted")?;
        Ok((challenge.id, nonce))
    }

    pub(crate) fn note_solution(
        &mut self,
        generation: Generation,
        nonce: u64,
    ) -> Result<(), &'static str> {
        let challenge = match generation {
            Generation::Current => &mut self.current,
            Generation::Previous => &mut self.previous,
        }
        .as_mut()
        .ok_or("bad puzzle challenge")?;
        challenge.next_nonce = challenge.next_nonce.max(nonce.saturating_add(1));
        Ok(())
    }
}

struct CancelOnDrop(Arc<Cancellation>);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

pub(crate) async fn solve(
    challenge: [u8; 16],
    peer: &str,
    bits: u32,
    start: u64,
) -> Result<u64, Error> {
    let cancellation = Arc::new(Cancellation::new());
    let _guard = CancelOnDrop(Arc::clone(&cancellation));
    solve_with_cancellation(challenge, peer, bits, start, cancellation).await
}

async fn solve_with_cancellation(
    challenge: [u8; 16],
    peer: &str,
    bits: u32,
    start: u64,
    cancellation: Arc<Cancellation>,
) -> Result<u64, Error> {
    if bits == 0 {
        return Err(Error::Reply("bad puzzle difficulty"));
    }
    if bits > crate::MAX_PUZZLE_BITS {
        return Err(Error::Reply("puzzle too hard"));
    }
    let peer = peer.to_owned();
    let worker = Arc::clone(&cancellation);
    let task = tokio::task::spawn_blocking(move || {
        dyapp_p2p_net::puzzle::solve_cancellable(&challenge, &peer, bits, start, || {
            worker.is_cancelled()
        })
    });
    match tokio::time::timeout(crate::OPERATION_TIMEOUT, task).await {
        Ok(Ok(Some(nonce))) => Ok(nonce),
        Ok(Ok(None)) => Err(Error::Reply("puzzle cancelled")),
        Ok(Err(_)) => Err(Error::Request("puzzle solver failed".into())),
        Err(_) => {
            cancellation.cancel();
            Err(Error::Timeout)
        }
    }
}

impl Node {
    // Sends `request` without a puzzle, and once more with a bounded fresh solution.
    pub(crate) async fn search_puzzled(
        &mut self,
        request: impl Fn(Option<proto::Puzzle>) -> search_request::Request,
    ) -> Result<proto::SearchResponse, Error> {
        let response = self.search(request(None)).await?;
        if response.status != i32::from(Status::Puzzle) {
            return crate::search::response_ok(response);
        }
        if response.puzzle_bits == 0 {
            return Err(Error::Reply("bad puzzle difficulty"));
        }
        if response.puzzle_bits > crate::MAX_PUZZLE_BITS {
            return Err(Error::Reply("puzzle too hard"));
        }
        let generation = self
            .puzzle
            .admit(&response.puzzle_challenge, Instant::now())
            .map_err(Error::Reply)?;
        let (challenge, start) = self.puzzle.next_nonce(generation).map_err(Error::Reply)?;
        let peer = self.swarm.local_peer_id().to_base58();
        let nonce = solve(challenge, &peer, response.puzzle_bits, start).await?;
        self.puzzle
            .note_solution(generation, nonce)
            .map_err(Error::Reply)?;
        let puzzle = proto::Puzzle {
            challenge: challenge.to_vec(),
            nonce,
        };
        let response = self.search(request(Some(puzzle))).await?;
        if response.status == i32::from(Status::Puzzle) {
            return Err(Error::Reply("puzzle rejected"));
        }
        crate::search::response_ok(response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_previous_future_stale_and_oversized_hints_are_distinct() {
        let now = Instant::now();
        let mut hints = Hints::default();
        for size in [0, 15, 17, 32] {
            assert_eq!(
                hints.admit(&vec![1; size], now),
                Err("bad puzzle challenge")
            );
        }
        assert_eq!(hints.admit(&[1; 16], now), Ok(Generation::Current));
        assert_eq!(
            hints.admit(&[1; 16], now + Duration::from_secs(59)),
            Ok(Generation::Current)
        );
        assert_eq!(
            hints.admit(&[2; 16], now + Duration::from_secs(59)),
            Err("future puzzle challenge")
        );
        assert_eq!(hints.admit(&[2; 16], now + ROTATE), Ok(Generation::Current));
        assert_eq!(
            hints.admit(&[1; 16], now + Duration::from_secs(119)),
            Ok(Generation::Previous)
        );
        assert_eq!(
            hints.admit(&[1; 16], now + PREVIOUS_WINDOW),
            Err("stale puzzle challenge")
        );
        assert_eq!(
            hints.admit(&[2; 16], now + PREVIOUS_WINDOW),
            Err("stale puzzle challenge")
        );
        assert_eq!(
            hints.admit(&[3; 16], now + PREVIOUS_WINDOW),
            Ok(Generation::Current)
        );
    }

    #[test]
    fn nonces_are_not_replayed_and_exhaustion_is_explicit() {
        let now = Instant::now();
        let mut hints = Hints::default();
        assert_eq!(hints.admit(&[1; 16], now), Ok(Generation::Current));
        assert_eq!(hints.next_nonce(Generation::Current), Ok(([1; 16], 0)));
        assert_eq!(hints.next_nonce(Generation::Current), Ok(([1; 16], 1)));
        assert_eq!(hints.admit(&[2; 16], now + ROTATE), Ok(Generation::Current));
        assert_eq!(hints.next_nonce(Generation::Previous), Ok(([1; 16], 2)));
        hints.current.as_mut().unwrap().next_nonce = u64::MAX;
        assert_eq!(
            hints.next_nonce(Generation::Current),
            Err("puzzle nonce exhausted")
        );
    }

    #[tokio::test]
    async fn solver_is_bounded_cancellable_and_verifiable() {
        let cancelled = Arc::new(Cancellation::new());
        cancelled.cancel();
        assert!(matches!(
            solve_with_cancellation([3; 16], "peer", 12, 0, cancelled).await,
            Err(Error::Reply("puzzle cancelled"))
        ));
        assert!(matches!(
            solve([3; 16], "peer", 0, 0).await,
            Err(Error::Reply("bad puzzle difficulty"))
        ));
        assert!(matches!(
            solve([3; 16], "peer", crate::MAX_PUZZLE_BITS + 1, 0).await,
            Err(Error::Reply("puzzle too hard"))
        ));
        let nonce = solve([3; 16], "peer", 8, 0).await.unwrap();
        assert!(dyapp_p2p_net::puzzle::solved(&[3; 16], "peer", nonce, 8));
        let cancellation = Arc::new(Cancellation::new());
        drop(CancelOnDrop(Arc::clone(&cancellation)));
        assert!(cancellation.is_cancelled());
    }
}
