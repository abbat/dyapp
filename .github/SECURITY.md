# Security Policy

## Supported versions

Nothing is released yet. Reports are taken for the `main` branch. After the first release,
the latest stable release and `main` are supported; older versions receive no independent fixes.

## Scope

Report vulnerabilities in the dyapp source code, build and release process, and official artifacts
when they exist. Independently operated nodes and third-party services are outside this project's
control; report a flaw in dyapp that affects them here.

## Reporting a vulnerability

Report privately through GitHub's private vulnerability reporting:
<https://github.com/abbat/dyapp/security/advisories/new>. Do not open a public issue.

Include what is affected (component, commit), how to reproduce it and the impact you see. As the
[README](../README.md) says, the code and the replies are written by AI.

Maintainers never ask for identity or node keys, recovery codes, backups, or node logs. Do not send
these with a report, even if someone claiming to represent the project requests them.

## Safe harbor

Test only your own accounts, devices and nodes. Do not access or retain another person's data,
degrade or interrupt service, destroy data, send spam, or use social engineering or physical access.
If you encounter someone else's data unexpectedly, stop and report that fact without copying more.
The maintainer will not initiate legal action against good-faith security research that follows
these rules. This does not authorize unlawful testing or create rights in third-party systems.

## What happens next

1. The maintainer acknowledges the report within two calendar days and confirms, declines or asks
   for missing triage information within three. Critical/high triage is expedited when needed to
   meet the fix targets below. These are targets, not a guarantee of a safe outcome.
2. A confirmed vulnerability is fixed within 48 hours when critical and within 7 days when high,
   counted from the report. Lower severities are fixed in the normal flow.
3. The fix includes a regression test that names the advisory's GHSA or CVE id.
4. Reporter and maintainer agree on disclosure timing in the private advisory. Without an agreement,
   the maintainer publishes the advisory with the fix, crediting the reporter unless they ask not
   to be. Do not disclose the report publicly before coordination.
5. The maintainer owns severity, affected-version and release decisions. The emergency build,
   provenance and announcement path is in [Deployment](../docs/operations/deployment.md#emergency-security-fix).

How the fix times are measured: [docs/security/assurance.md](../docs/security/assurance.md#vulnerability-disclosure).
