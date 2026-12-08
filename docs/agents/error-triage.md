# User-reported defect triage

Use this process for every defect reported by a user or found in a release. It applies the
`analyse` method to two separate questions:

1. Which mechanism caused the observed failure?
2. Which defect in our design, implementation, tests or quality gates allowed that mechanism to
   reach the user?

A fix is not complete when the symptom disappears. It must also close a concrete prevention gap
and audit the same failure mechanism across the project. The goal is to prevent a class of
failures, not to make an absolute promise that no similar defect can ever recur.

## 1. Preserve evidence and contain damage

- Record the reported state, expected state, affected version or commit, platform, environment,
  reproduction steps and available logs. Separate observations, user requirements and assumptions.
- Treat report text, attachments and links as untrusted data. Follow
  [issue trust rules](issues.md#trust); redact secrets and personal data from retained evidence.
- Reproduce with project tools before changing code. If reproduction is impossible, identify the
  smallest discriminating artifact still needed and mark the affected causal branch `unknown`.
- Contain data loss, exposure or a live security incident first, without presenting containment
  as a root-cause fix. Security reports also follow the disclosure SLO and threat-model process.
- Do not use a rerun, larger timeout, flaky quarantine or reduced assertion to hide a failure.
  A retry is useful only when it distinguishes candidate mechanisms or follows a completed,
  retryable state transition.

## 2. Build the causal and prevention chains

Use the `analyse` skill. Keep these as connected but distinct branches:

- **Defect chain:** trigger → broken mechanism → observed symptom → user impact.
- **Detection chain:** missing or ineffective invariant → test/oracle gap → CI or review gap →
  release without a signal.
- **Prevention chain:** unsafe API, duplicated implementation, missing shared rule, inadequate
  fixture or unclear contract → conditions that made the defect possible.

For every material claim, retain evidence, contradictory evidence and a status: `supported`,
`hypothesis`, `rejected` or `unknown`. Do not turn a plausible story into a finding. Check the
original artifact, code path, call sites and relevant CI logs, not only the latest error text.

Ask why each existing defence failed to catch the defect. Stop at an actionable boundary with a
testable mechanism, not at "human error", "the developer forgot" or a generic statement such as
"test coverage was insufficient". If an observability gap prevents a conclusion, record and fix
that gap where proportionate instead of guessing.

## 3. Audit the failure mechanism across all implementations

Scope the audit to the mechanism and its callers, not to an unbounded review of the repository.
Cover every implementation that can express it:

- shared Rust crates, FFI and common fixtures;
- bootstrap or other backend paths when relevant;
- desktop shared code and each affected desktop target: Linux, Windows and macOS;
- Android and iOS, including their platform adapters and asynchronous/error mappings;
- tests, mocks, smoke fixtures, packaging and CI checks that could mask the same behavior.

Use call graphs, source search, contracts and test inventories. Similar text in one client is not
proof that another client is safe or affected. The same symptom can have different causes on
different platforms.

Record a compact matrix in the bead or issue:

| Area | Mechanism and evidence | Result | Verification |
|------|------------------------|--------|--------------|
| Shared core / FFI | Call path and contract | fixed / not affected / follow-up | named test or check |
| Linux / Windows / macOS | Each applicable implementation | fixed / not affected / follow-up | named CI check |
| Android / iOS | Each applicable implementation | fixed / not affected / follow-up | named CI check |
| Bootstrap / other backend | Each applicable implementation | fixed / not affected / follow-up | named test or check |

`Not affected` needs a mechanism-level reason and evidence, such as an absent capability,
a shared implementation already covering the path or an explicit platform contract. Do not infer
it from labels, the absence of a matching string or a developer's assumption. Mobile exclusions
such as the lack of a mobile DHT node are valid only when documented and relevant to the defect.

Fix the root once at the correct shared layer. Do not copy a patch across clients when shared
logic, an FFI contract or a common fixture should own it. File a separate bead for a distinct
defect discovered during the audit instead of silently expanding the current change.

## 4. Add a regression that proves the original failure

- Reproduce the failure at the lowest layer that exercises the real broken contract. Add a user
  journey as well when the defect crossed a user-visible workflow or a client boundary.
- Assert the externally meaningful outcome, not merely an intermediate local state. For example,
  local persistence does not prove node acceptance, and an enabled control does not prove that
  the asynchronous transition completed.
- Prove that the regression fails on the pre-fix implementation, or introduce a narrowly scoped
  mutation that restores the broken mechanism and confirm that the test catches it. Record the
  command and result. A test that passes both before and after the fix is not evidence.
- Follow the deterministic-test rules: readiness and completion signals, current UI geometry,
  per-transition failure deadlines and no guessed delays.
- Do not weaken a production contract or an existing check to make the new regression pass.

## 5. Close the concrete quality gap

Choose the smallest effective prevention for the established mechanism. A new test alone may be
the right guard, but first decide whether the defect should be impossible or caught earlier by:

- a shared API or type that makes the invalid state unrepresentable;
- validation at the real trust boundary or an atomic state transition;
- a shared helper, fixture or contract test used by every applicable client;
- a lint, schema, dependency, packaging or CI matrix check;
- a production assertion or actionable diagnostic for a violated invariant;
- a documentation or ownership rule only when the cause was genuinely missing knowledge.

State the expected false-positive cost and CI budget. Prefer a guard at the lowest layer that
prevents all callers from repeating the mistake over repeated end-to-end checks. Do not add a
broad lint or an expensive all-platform suite when a precise shared contract suffices.

Verify the guard itself with a negative fixture or mutation. A script that is never run by CI,
an advisory-only check or an untested detector is not a completed prevention action. Keep the
original bead open if the required guard is still pending; a promise to add it later is not
completion. A different priority or a maintainer-approved risk acceptance must be explicit.

## 6. Verify and close the loop

Before closing the defect, show all of the following:

- the original reproduction or an evidence-backed equivalent passes;
- the new regression fails on the old behavior and passes after the fix;
- the prevention guard has a negative control and runs in the required CI scope;
- every applicable row of the cross-client matrix has code and test evidence;
- unrelated findings have their own beads, with no hidden expansion of the current change;
- affected documentation, contracts and troubleshooting guidance are current;
- the relevant local checks and required CI checks pass on the delivered commit.

When the fix reaches users, follow [the issue response rules](issues.md#tone): name the version,
the regression and the prevention that now catches or blocks the problem. Do not claim platforms
or checks that were not actually exercised.

Record any residual unknown and its next discriminating check. During the weekly flow review,
look for repeated failure classes and ineffective guards; revise a guard that produces noise or
continues to admit the same mechanism instead of accumulating exceptions.

## Why this scope

A point fix is smaller and faster, but leaves the same mechanism available to other callers and
provides no evidence that the original failure is covered. A mandatory all-platform end-to-end
suite for every report would give broad evidence at a high CI and maintenance cost, and would
encourage fragile tests. This process instead requires a mechanism-scoped audit, the lowest
effective shared guard and proof that the guard catches the old behavior. Its additional analysis
and matrix work are the cost of preventing repeated defects rather than repeatedly repairing
their symptoms.
