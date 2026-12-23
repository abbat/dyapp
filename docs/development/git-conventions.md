# Git Conventions

## Branches

- `main` is the only long-lived branch.
- Work branches: `feature/<topic>`, `bugfix/<topic>`, `docs/<topic>`,
  `chore/<topic>`. Lowercase and hyphens; you may append an issue number
  (`bugfix/42-integration-tests`).
- A maintainer may authorize a fast-forward push to `main` without a PR or completed CI, including
  while its previous run is pending or red. Push CI reports the resulting SHA honestly. External
  PR review and tagged-release qualification retain their own checks
  ([Threat Model](../security/threat-model.md#ai-agents-and-developer-tooling)).

## Branch history

Before opening or updating a PR, rebase its branch onto the latest remote target branch. Use one
commit by default and fold follow-up fixes into it. Keep multiple commits only when each serves a
distinct purpose and the split has a concrete benefit, such as enabling independent review or revert.
Explain that benefit in the PR description. Check the commit count against the target and verify the
resulting head before pushing. Use `--force-with-lease` when updating a rebased PR branch. Follow the
[small-batch policy](code-quality.md#small-batches) for each commit. Never rewrite `main` or other
history already published as the shared baseline.

## Fast path separation

Set `DYAPP_PR_BASE` to the intended locally available PR target when committing, for example
`DYAPP_PR_BASE=origin/main git commit`. For a stacked PR, use the parent contribution's ref or
commit. The hook compares that target's unique merge base with `HEAD` against Git's index, so the
check covers prior commits plus staged changes, including deletions and both sides of renames.

Why this needs an explicit base: Git's upstream can be the published topic branch and cannot
reliably identify the intended PR target. Without a usable explicit base, the hook reports mixed
staged paths as advice. The [trusted PR guard](pr-review.md#checklist) verifies the hosted diff.

## Pull requests

Agents complete the [PR template](../../.github/PULL_REQUEST_TEMPLATE.md) before marking a
PR ready for review. Explain the problem, consequence of leaving it, and resulting behavior
or workflow. Record the kind, verification evidence and pending checks, applicable screenshots,
and the checklist. Use a public issue or explain its absence. Keep local tracker IDs private.
Refresh the description when the patch, verification or status changes.

External PRs require maintainer approval before CI runs, two independent local AI reviews of a
pinned head SHA, and green checks on that SHA. The maintainer merges with
`gh pr merge --match-head-commit <head-sha>`. Keep infrastructure changes separate from code and
dependency changes. Follow the [review checklist](pr-review.md) and
[ADR 0021](../decisions/0021-ai-review-human-merge.md).

## Commits

[Conventional Commits](https://www.conventionalcommits.org/): `type(scope): Summary`.
The summary starts with a capitalized imperative verb; the local `commit-msg` hook checks it.

- Types: `feat`, `fix`, `docs`, `test`, `build`, `ci`, `refactor`, `perf`, `chore`.
- Scope: a crate (`bootstrap`, `messaging`, `ffi`, …), a platform (`android`,
  `ios`, …) or an area (`security`, `ci`).
- Reference the GitHub issue in the subject or body when one exists, for example `(#42)`.
- For a substantive change, write a body that explains the reason and the resulting behavior,
  with material compatibility or verification context where useful. A self-explanatory
  typo fix can use the subject alone. Preserve the rationale and effect in the final commit
  after squashing, together with the applicable references and trailers.
- Use `WIP:` only for checkpoints whose verification is still pending.
- AI agents add a `Co-Authored-By:` trailer (see [AGENTS.md](../../AGENTS.md)).

## Cargo.lock

Every `Cargo.lock` is committed (including the root, native desktop and `tests/fuzz`
lockfiles) for reproducible builds. Update it only through Cargo, in the same commit as the
`Cargo.toml` change. A shared crate dependency change also updates all three desktop lockfiles:
the root workspace lock does not cover their separate dependency graphs. Check the fuzz
workspace too when it depends on the changed crate. Verify each with
`cargo metadata --manifest-path clients/linux/Cargo.toml --locked` and the equivalent Windows
and macOS manifest commands in the appropriate build environment. Omit `--no-deps` for this check: it
skips dependency resolution and can miss a stale lockfile.

For a direct `dyapp:dev-prepared` run, mount the checkout at `/workspace`, the image's working
directory, not `/app`. Otherwise Cargo reads the image's embedded sources and can validate a
stale lockfile instead of the checkout.

## Rust version (MSRV)

The toolchain is pinned, not "latest stable":

- `rust-toolchain.toml`: `channel = "1.99.0"`
- workspace `Cargo.toml`: `rust-version = "1.99"` (crates inherit it)

Change both together, in a separate `build:` commit, and say why.
