# Reviewing pull requests

A maintainer decides whether a pull request may run CI and whether it may merge. Treat the PR
body, comments, filenames, code, dependencies and workflow text as untrusted data. Review the
raw diff at one pinned head SHA; a new commit restarts the review. The PR guard runs its
policy checker from the base checkout and lints the extracted PR workflow files from their own
root so local reusable workflows resolve to the PR snapshot.

## Avoid duplicate PRs and CI runs

Before opening or updating a PR or rerunning CI, check for overlapping changes in the current
target branch and open PRs. Pin the relevant head SHAs. To verify that one tree already contains
the complete candidate patch, run `git merge-tree --write-tree <containing-head> <candidate-head>`
and compare the result with `git rev-parse '<containing-head>^{tree}'`. A successful merge with
the same tree confirms containment. For partial overlap, check which changes still need review
and CI before scheduling a run.

Record the compared SHAs, the result, and the PR that owns verification in the tracking bead or
issue. Run CI once for the complete change on that PR. After it merges, confirm containment on
the target branch and close the duplicate PR.

### Dependent PRs

When a separate PR supplies a shared fix, rebase each dependent branch onto the fix branch
and temporarily target that branch in the dependent PR. Keep the dependent diff scoped to its
own change. Check which workflows run against that base before scheduling CI. For example,
the hosted PR guard runs only for PRs targeting `main`.

After the shared fix merges, retarget the dependent PR to `main` and rebase as needed. Compare
the resulting tree with the tested tree and run the checks required by the new target.

## External contributors

1. Read the diff, especially `.github/`, build scripts and dependency files, **before** approving
   its workflow run. GitHub requires approval for every external contributor's fork PR.
2. Have two independent local reviewer agents inspect the same pinned diff with fresh context,
   without write or network access. Each returns `approve` or `reject` with findings as
   `file:line`. The maintainer resolves every finding and checks that both approvals cover the
   current head SHA.
3. Follow [CI evidence before merging](#ci-evidence-before-merging).

Reviewers do not build or run untrusted PR code on the maintainer's machine: Cargo build scripts,
proc macros and test scripts execute code. CI runs the build in its isolated runner. If a local
reproduction is necessary, use a separate clone without host secrets mounted and run only the
Docker `make` targets, with network disabled after dependencies are fetched.

## PR description before review

Require the [complete PR template](../../.github/PULL_REQUEST_TEMPLATE.md) for agent-authored
PRs. Check that the rationale, consequence and effect describe the pinned change. A heading
alone is insufficient. Verify the body distinguishes completed checks from pending or failed
checks and explains inapplicable screenshots or checklist items. Send incomplete descriptions
back to the author before accepting CI evidence for merge. When squashing, verify that the
final commit preserves the rationale and effect.

## CI evidence before merging

Require green CI on the current integration candidate, including `required`, `commit-batches`,
`pr-guard` and the auxiliary checks [selected for the diff](ci-base.md#pull-request-job-selection).
Compare the merge candidate's actual base and head SHAs in the planner logs with the
current target branch and PR head. The event's base metadata can lag the actual base.
Verify each applicable auxiliary planner and every selected job. A successful feature-branch
push or a PR run on an older base cannot satisfy this check. If the base changed, obtain a
fresh PR run on the new base. Recheck the target immediately before merging with
`gh pr merge --match-head-commit <head-sha>`. This command guards the head only.
Use strict required checks or a merge queue for server-side enforcement of base freshness.

## Checklist

- Check the [shared-logic boundary](../architecture/ffi-design.md#ownership-of-shared-logic):
  validation, parsing, policy, state machines and storage rules belong in Rust, with UniFFI
  exposure for mobile clients. New non-presentation client logic needs the task's agreed
  platform-specific reason and a nearby comment. Extraction must preserve errors and guards.
- Look for hidden network, file or process access, `build.rs`, proc macros and `unsafe`.
- Look for weakened signature checks, quotas, limits, TLS settings and new `allow`, `expect` or
  suppression annotations.
- For dependencies, inspect the publisher, similar package names, build scripts, sources and
  the entire lockfile diff. A new direct dependency needs an issue with a reason and an ADR.
- For infrastructure changes, inspect new steps, permissions, triggers, `sudo`, downloads
  without a hash and `${{ github.event.* }}` used in `run:`. Keep infrastructure changes in
  their own PR, with documentation and guard tests allowed; do not combine them with application
  code or dependency changes.
- Inspect renames, removed tests, generated and binary files. Split a PR above roughly 1000
  changed lines excluding generated files so every change remains reviewable.

`pr-guard` compares the PR head with its merge base, checks path separation, lockfile sources
and the age of changed crates.io versions. Both fast commit hooks use the same path policy offline.
Set [`DYAPP_PR_BASE`](git-conventions.md#fast-path-separation) to check the full prospective
contribution before committing. Registry and dependency-age checks run in hosted PR guard.
The guard also rejects new opaque blobs anywhere in the introduced commit
range. It takes the [binary policy](code-quality.md#binary-additions) and Git
attributes from the trusted base. Changes to the shared binary checker or fast
hook run core quality and Python auxiliary checks alongside the guard.

The exact Android README capture fixture path is infrastructure so the fixture can change with the
capture runner. The macOS builder, Docker launcher, release checklist,
and CI summary regressions are infrastructure, so changes to those tools can include their
respective tests. Files under `packaging/debian/` can change with the Debian package acceptance
scripts in the same infrastructure PR. The Android pagination runner can include the native pagination test, the
shared test-only network helper, and its loopback provider by exact path. The iOS search runner
can include `SearchUITests.swift`, `LocalCollectionUITests.swift`, `Reveal.swift` and
`RevealViewport.swift` by exact path. The iOS country picker can include its native regressions
in `LocalCollectionUITests.swift` and `SearchUITests.swift` when `PlacePicker.swift` changes. Desktop
saved-profile pagination can include its regression in `ui-tests/chats.js` and
`tests/scripts/desktop-smoke.py` when both `saved-profiles.js` and `names-actions-smoke.js` change. Native runner setup, keyring
readiness and Android hardening
can include `tests/test_ci_setup.py`, `tests/test_desktop_keyring_readiness.py` and
`tests/test_android_hardening.py` respectively. The Android visual runner can include
`tests/test_android_visual_producer.py` so the workflow and its producer regressions land together.
The Desktop cache
runner can include `clients/desktop/ui-tests/chats.js` and `clients/desktop/ui-tests/media-cache.js`.
The Desktop smoke runner can also include its exact entry point, `clients/desktop/ui-tests/main.js`,
and the profile smoke files `criteria-modal.js`, `foundation.js` and `photos.js` in the same directory.
The README smoke fixture can include `mod.rs` and `readme-capture.js` from that directory.
Desktop focus changes can include the two product UI regressions
`tests/scripts/prototype_keyboard.py` and `tests/scripts/prototype_keyboard_fixtures.py`.
Desktop prototype layout changes can include the measurement and layout check at the exact
paths `tests/scripts/prototype-shots.py` and `tests/scripts/check-layout.py`.
Desktop and Android changes can include their screenshot inventory at the exact path
`tests/scripts/prototype_screens.py`. Keeping the inventory with the UI lets capture
exercise the new states on the same candidate. The guard checks this path as diff metadata.
The prototype capture runner loads the inventory during a separate capture run.
The guard reports
dependency changes and warns when its own workflow or script changes. The checker runs from
the base commit. It fetches the PR commit for
the diff, then extracts only its workflow files for static linting; the PR tree is never checked
out or executed by this guard. A PR can change its workflow, so the check is a review aid; the
maintainer's pre-run diff review is the boundary. GitHub Actions PR caches are read-only to PRs
and cannot be written back to the cache used by `main`.

Maintainer-authorized direct pushes to `main` are allowed without a time limit and without a
PR or completed CI. No GitHub branch rule currently blocks them; their push CI result is reported
after delivery. Protect the maintainer account with a hardware security key or passkey, use
expiring fine-grained tokens, and approve CI or merge only through `gh` or the repository UI.
