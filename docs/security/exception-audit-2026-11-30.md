# Repository exception audit — 2026-11-30

Scope: the complete inventory in [Exception audit inventory](../development/practices.md#exception-audit-inventory).
The October record was not present in this checkout, so this review creates the November record rather
than claiming a backfill. Every current category was inspected; no threshold was lowered and no alert
was dismissed by this audit.

## Decisions and evidence

| Source | Review and decision | Evidence and next trigger |
|---|---|---|
| Rust advisories and dependency/version exceptions | Retain only exceptions whose dependency path and expiry remain valid. **New follow-up required:** `RUSTSEC-2026-0543` (`chrono` is unmaintained) is present in `clients/linux`, `clients/macos` and `clients/windows` lockfiles. A replacement/migration or an explicit maintainer risk acceptance is required; it is not a false positive. | OSV API record `RUSTSEC-2026-0543`; Scorecard alert **36**; `grep -l '^name = "chrono"$' -- */Cargo.lock`. Recheck after migration and at the December review. |
| Scanner dismissals | **Follow-up retained.** Alert **36** requires the chrono disposition above. Alert **25** requires the maintainer's branch-protection/ruleset decision; repository settings are not changed by this audit. Zero open Dependabot and zero open secret-scanning alerts were returned. | `gh api --paginate --method GET repos/abbat/dyapp/code-scanning/alerts -f state=open`: 2 Scorecard alerts; `dependabot/alerts`: 0; `secret-scanning/alerts`: 0. Review after settings/dependency changes. |
| Secret-scan suppressions | Retain only exact fingerprints for known false positives and the documented test vector. No new suppression and no broad allow rule was added. Historical leaked material is not treated as a false positive without a matching fingerprint. | `.gitleaksignore` and inline allowances inspected against the current source; full-history gitleaks runs in quality. Re-run after every related source change. |
| CI escape hatches and mutation skips | Historical `Large-Change:`, `Size-Increase:`, `Docs-Unchanged:` and `Quorum: not-needed` trailers remain immutable evidence, not standing permission. Each new use needs fresh justification. Mutation skips must retain a reason and current applicability. | `git log --format=%B` and current Rust `#[mutants::skip]` sites. Reject rationale-free or stale new hatches. |
| Ratchet budgets and quarantine | No budget was raised to clear CI. Empty `flaky` and `size.files` inventories are not proof of quality by themselves; current source budgets, panic/mutation/scorecard checks and artifact-size measurements still decide. | `tests/scripts/baselines.toml`, `tests/scripts/artifact-sizes.json`, current quality and size reports. Tighten only after fresh measurements. |
| Historical check cutoffs | Keep the existing commit and batch cutoffs unless a separate evidence-backed change is approved. No cutoff was moved during this review. | `tests/scripts/check-repository.py` `BASELINE` and `[batches].base` in `baselines.toml`; `git merge-base --is-ancestor` remains the validation mechanism. |
| Lint and dependency-tool suppressions | Retain narrow, explained suppressions. Unused suppressions are technical debt, not a reason to disable a rule globally. Biome rejects unused suppression comments; hadolint and buf do not, so those sites need explicit review. | Rust `#[allow]`, Python `# noqa`, Kotlin `@Suppress`, `.flake8`, `detekt.yml`, `biome.jsonc`, `.rumdl.toml`, `.hadolint.yaml`, `proto/buf.yaml` and `buf:lint:ignore` sites. Revalidate on tool updates. |
| Dependency age and registry exceptions | Existing entries expire on their encoded dates; no exception was extended without a new upstream review. `osv-scanner.toml`, `deny.toml`, `.cargo/audit.toml`, Dependabot ignores and dependency-age entries remain subject to their concrete fixed-version triggers. | `tests/scripts/check-dependency-age.py` and advisory-ignore checks in quality. Remove stale entries when their fixed version lands. |
| CI artifact and release exceptions | No artifact-size or release-policy exception was added. Existing package-size measurements remain evidence, not permission to bypass release checks. | `tests/scripts/artifact-sizes.json` and release-size workflows. Re-measure on dependency or package-content changes. |

## Follow-up and next review

- The chrono replacement/risk decision is tracked as a **P1 security bug** in the local release tracker.
- Branch protection and Scorecard alert disposition remain tracked as **P4 release-infrastructure** work.
- Full `make quality` is the regression gate for this record; a failing check reopens the corresponding item instead of creating an exception.
- **Next review: 2026-12-31**, or immediately after a dependency, tool rule, scanner alert or affected code path changes, whichever is earlier.
