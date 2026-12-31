# 0041. Adaptive node-local defence against coordinated agent swarms

- **Status:** Accepted
- **Date:** 2026-12-31

## Context

[ADR 0008](0008-sybil-and-eclipse-defences.md) makes free identity creation expensive, but its costs
are mostly static. A few thousand automated agents can register fresh identities and then either
flood requests or deliberately trigger the current load puzzle. The current puzzle already rotates a
challenge, raises difficulty from 12 bits under queue pressure and decays it after recovery. Raising
it to 20 bits would make an honest phone wait minutes and would let attackers deny service merely by
creating load.

The defence must remain node-local: no vote or global reputation. Every increase has a ceiling and
decays, established identities keep useful service, and clients accept difficulty hints only within
compiled bounds. An attacker must not be able to lock out honest newcomers just by forcing a harder
puzzle. Established-looking keys alone are not proof of honesty: an attacker can age or stockpile
identities.

## Decision

Keep the existing adaptive load puzzle, with these changes:

1. **Cap query/load difficulty at 12 leading zero bits.** It starts at 12 only while the median queue
   wait exceeds 100 ms and turns off when the median is below 50 ms. It never rises above 12. Existing
   challenge rotation and replay protection stay in place.
2. **Reserve 25% of query-service capacity for newcomers.** Every peer and IP group shares the other
   75% by current valid work. A newcomer with no valid history gets an equal share of the reserved
   quarter. Reserved work is not transferable to older identities under attack.
3. **Bound every weight.** Valid current work can move an identity only inside its fair share, never
   above the cap for one identity or group. Age alone grants nothing. Reserved capacity and weights
   use monotonic time and decay after a day with no valid work.
4. **Keep overload visible and retryable.** A full bounded queue can refuse excess work with
   `RATE_LIMITED`, but it cannot permanently ban a new identity or raise its puzzle past the cap.
   Existing whole-request deadlines and response-size limits remain unchanged.

The puzzle is one cost layer, not a promise of availability or uniqueness. The 30-day newcomer quota,
per-IP/group limits, Peer ID proof of work, local reputation and response validation all remain.

## Cost and wait model

The model deliberately uses the historical conservative SHA-256 cost of 5 ms per candidate solution,
not a promise about current hardware. At 12 bits, the expected work is `4096 × 5 ms = 20.48 seconds`
per puzzle. One million fresh puzzle solutions cost 20.48 million CPU-seconds, about 237 CPU-days.

- One 16-core attacker needs about 14.8 days to create one million puzzles.
- A swarm of 1,000 such agents needs about 21.3 minutes. Swarm scale changes who pays the cost; it
  does not make the attack free or the defence perfect.
- At the current default warm capacity of 500 queries/s, the reserved 25% serves 125 newcomers/s.
  One thousand newcomers per second therefore wait about 8 seconds for a reserved slot, or about
  28.5 seconds including one expected puzzle. This fits the 30-second target.
- At 10,000 newcomers/s the expected slot wait is about 80 seconds, or 100.5 seconds with a puzzle.
  The overload is visible and retryable rather than a permanent lockout.

Difficulty cannot be raised beyond this model by an attacker. The other 75% is bounded by current
valid work, so a swarm cannot claim a larger share merely by being old or numerous. If dishonest
history also validates, its weight is still capped: this is an accepted residual, not a claim that
stockpiled established identities are impossible.

## Alternatives

### Static quota without a load puzzle

Pros: simplest behavior and no solver work. Cons: a distributed swarm pays only identity costs and
can occupy every queue slot. It offers no load-adaptive price for request floods and is rejected.

### Difficulty that rises to 20 bits

Pros: much higher nominal cost per request. Cons: attackers choose when to impose it, and honest
newcomers wait minutes. That creates a cheap denial-of-service lever and is rejected.

### Established-identity grace instead of reserved capacity

Pros: honest established users avoid repeated puzzles and keep low latency. Cons: aging and
stockpiling keys bypass the exemption, while newcomers still wait. Exemptions also create a second
policy that attackers can farm. It is rejected as the main defence; bounded valid-work weighting is
kept instead.

### Per-byte inactivity timeouts

Pros: frees stalled requests without a puzzle. Cons: one-byte trickling is cheap for attackers and
penalizes slow but valid peers. Existing whole-request deadlines already bound this work. Per-byte
rules are not a substitute for queue fairness and are not added.

## Consequences

- Node-local configuration and validation cap `max_puzzle_bits` at 12. No client accepts a higher
  advertised difficulty, and client solvers also stop at 12.
- Honest newcomers get a bounded fair-share path even while attackers consume the other 75%.
  Attackers can still create overload, delay and `RATE_LIMITED`, but cannot choose an unbounded
  difficulty or permanent exclusion.
- Valid established work influences only a capped share. Privacy-sensitive local history is not
  published or shared and resets after inactivity; no network reputation or vote is introduced.
- CPU and queue limits do not prevent Sybil identities, stockpiling or distributed solving. The
  defence raises their cost and preserves a measured newcomer lane; it is not a uniqueness proof.
- The exact 5 ms and 500 queries/s values are model inputs, not measured guarantees. Implementation
  must retain slow-device and overloaded-queue fixtures and document any changed capacity inputs.

## Acceptance evidence and implementation stages

The following finite implementation beads will be created after approval; no production change is
authorized by this draft.

1. **Puzzle and scheduler:** implement the 12-bit ceiling, decay, 25% newcomer reservation and
   bounded valid-work weighting with monotonic clocks and deterministic fixtures.
2. **Client hint/solver validation:** accept only current/previous challenges within the same bound,
   preserve replay protection and keep failure/retry behavior explicit.
3. **Adversarial verification:** measure one-million-solution cost, newcomer wait at 1,000/s and
   10,000/s, overload recovery, seeded schedule repeatability, stockpiled identities and oscillating
   valid/invalid history. Assert that no case raises difficulty above 12 or permanently bans a new
   identity.
4. **Protocol and lifecycle evidence:** verify current valid traffic, `RATE_LIMITED` recovery,
   cleanup on timeout, per-IP/group fairness, config validation and platform CI without new background
   traffic.
5. **Threat model and release docs:** update the agent-swarm row with this model and the accepted
   stockpiling/overload residuals; link the deterministic tests and record any changed model input.

The closing review must not accept a partial test matrix or a claim that the mechanism guarantees a
permanent global optimum.

## Executable evidence

`tests/scripts/search-model.py --self-check` asserts the historical 5 ms/hash cost model: 20.48
core-s per 12-bit solution, 20,480,000 CPU-s per one million solutions, 14.8 days on 16 cores and
21.3 minutes on 1,000 such agents. It also asserts newcomer waits of 28.48 seconds at 1,000/s and
100.48 seconds at 10,000/s, including one expected puzzle, with 64 newcomer and 192 established
slots and retryable overload. The default report retains these values.

Bootstrap queue fixtures prove seeded repeatability, every-fourth newcomer service under stockpiled
valid histories, weights capped at four under oscillating valid/invalid history, one-day decay,
full-queue recovery and no permanent newcomer ban. Puzzle fixtures cover repeated activation and
recovery without exceeding 12 bits. Client fixtures retain the same ceiling, challenge lifecycle,
nonce freshness and cancellation. Protocol evidence covers valid query flow, `RATE_LIMITED` with
`retry_after = 1` followed by admitted work after drain, per-IP-group fairness and exact-12 config
validation. Wall-clock jumps cannot refresh or prematurely expire valid work, and Android/iOS
resume hooks only move circuits on lifecycle transitions without background probes. Wire schemas
are unchanged. This is deterministic model and implementation evidence, not a hardware availability
benchmark; native CI acceptance remains required.
