# 0021. AI review with a human merge

- **Status:** Accepted
- **Date:** 2026-10-23

## Context

External contributors can submit code and workflow changes. GitHub cannot count local AI agents
as required account approvals, and a single maintainer cannot approve their own PR. Running
untrusted PR code on the maintainer's host also exposes local credentials and tools. We need a
review policy that fits this single-maintainer repository without presenting the PR guard as a
security boundary.

## Decision

The maintainer reads an external PR diff before approving its CI run. Two independent local AI
reviewers inspect a pinned head SHA as untrusted data, without write or network access; neither
runs PR code on the maintainer's host. The maintainer resolves findings, confirms green required
checks on the same SHA and merges with `gh pr merge --match-head-commit <head-sha>`. GitHub does
not require account review approvals for this process.

The maintainer may authorize direct fast-forward pushes to `main` without a PR or completed CI;
there is no time-limited bypass or signed-commit requirement. Current GitHub branch rules do not
block those pushes. External PRs retain their pinned review and green-check requirements, and
tagged releases retain their separate qualification. Infrastructure changes use a separate PR
from application code and dependencies.

## Consequences

A changed head invalidates the two local reviews. The maintainer must manually enforce their
independence and the pre-run workflow review. The guard reduces accidental and opportunistic bypasses, but a
compromised maintainer session can still make an authorized direct push. Push CI does not undo
that delivery; it reports the resulting source for repair.
