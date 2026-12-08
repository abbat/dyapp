# OpenMLS curve dependency migration

OpenMLS 0.9.2 uses `sew-mls-crypto` 0.11.7 for both the MLS provider and device
signature keys. The five affected lockfiles no longer contain `crypto-bigint` 0.5.5.
The [RUSTSEC-2026-0387](https://rustsec.org/advisories/RUSTSEC-2026-0387.html)
exception was removed from cargo-audit, cargo-deny and OSV.
The same migration removed `proc-macro-error2` and `libcrux-kem` from every tracked lock.
Their exceptions (`RUSTSEC-2026-0173`, `RUSTSEC-2026-0330` and `RUSTSEC-2026-0331`)
were also removed.

## Why

The previous provider and credential helper both reached the vulnerable version
through their P-curve dependencies. Sew resolves `crypto-bigint` 0.7.11 and
supports DYApp's sole suite, `0x0001`. Its registry release keeps stable OpenMLS
and avoids introducing an upstream Git pin. The stable libcrux candidate
introduced an unmaintained DRBG dependency. OpenMLS 0.10 RC requires a larger
version transition. See [ADR 0005](../decisions/0005-openmls-end-to-end-encryption.md).

## Compatibility fixture

`rust/messaging/src/mls/fixtures/openmls-0.9-rust-crypto-0.6/` holds hex-encoded
test-only state generated on 2026-10-24 with OpenMLS 0.9.1, RustCrypto 0.6.0,
BasicCredential 0.6.0 and suite `0x0001`. It contains two sealed device states, their
group ID, and an unused KeyPackage plus its hash reference. Identity secrets (`0x11` and
`0x22`) and sealing keys (`0x41` and `0x42`) are fixed test values, never production
secrets. The MLS signer, group and KeyPackage keys were created by the old provider.

`current_provider_opens_saved_mls_state_fixture` reads the fixture on every test run.
It checks both certified signers, loads both group states, exchanges a message, and
retrieves the exact unused KeyPackage from storage. It uses the stored hash reference
because KeyPackage validation would expire 30 days after capture. The ignored
`write_current_provider_fixture` can write experimental images under `build/`.
Keep the tracked baseline from the old provider.
