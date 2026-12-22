# Bootstrap node acceptance tests

> **Status: signed off.** The bootstrap node is accepted when every row below marked **exists**
> passes in CI (or in its named local command) and every remaining gap is closed or accepted under
> [Decisions](#decisions). Behaviour itself is described in
> [bootstrap.md](../architecture/bootstrap.md). Every check runs in at most 5–10 minutes; there are
> no nightly or long-running suites.

## Layers

Configuration seed parsing and real pinned-key negotiation tests live in
`src/config/seeds.rs`, preserving their original assertions and timeouts.
Search/incoming-group/general configuration boundaries are covered in
`src/config/validation.rs`, including literal network-name validation; shared temporary
fixtures remain test-only. Server clock-hint tests of node info, heartbeats and media live in
`src/service/clock.rs`. Media repair tests distinguish the final whole-copy lookup key from the
first shard-only key and check the inventory requested for each.

Search filter/place/scan-budget and invalid-condition unit tests live in
`src/search/query.rs`, using the existing SQLite fixtures in `search.rs`.
Record lifecycle, heartbeats, expiry and eviction tests live in
`src/search/lifecycle.rs`. Shared helpers are visible only to sibling test
modules. Digest mutation and inventory boundary cases live in `src/search/digest.rs`;
the existing digest-rebuild fixture remains in `search.rs`. Every search source
file now meets the 1000-line limit without an exception. These extractions
preserve runtime behavior, schema and assertions.

| Layer | What runs | Where | Command | In CI |
|-------|-----------|-------|---------|-------|
| **Unit** | Module tests in process; networking tests also use real loopback sockets | `#[cfg(test)]` in `rust/bootstrap/src/*.rs`, `rust/p2p-net/src/lib.rs` | `make test` | ci-base `core` |
| **Contract** | Golden wire/config fixtures and properties | `rust/bootstrap/tests/compatibility.rs`, `tests/properties.rs` | `make test` | ci-base `core` |
| **Functional** | One real `node::run` on loopback TCP, libp2p clients in the test | `rust/bootstrap/tests/protocol.rs` | `make test` | ci-base `core` |
| **E2E local** | Three `dyappd` processes on loopback, driven by `dyappd`'s client commands | `tests/scripts/network-test.py --local` | `rust-check.sh network` (no Make target) | ci-base `network` |
| **E2E Docker** | Three `dyappd` containers and a coturn relay on a Docker network | `tests/docker/compose.network.yml`, `tests/scripts/network-test.py` | `make test-integration` | no (local only) |
| **Memory plateau** | The suite's mailbox and media load repeated on three release `dyappd` for 5 minutes | `tests/scripts/network-test.py --plateau` | `make test-integration` (`rust-check.sh memory`) | no (local only) |
| **Rehearsal** | Cold start, two-holder canary, rolling upgrade from an older commit and rollback on three release `dyappd` with production defaults | `tests/scripts/rehearsal.py` | `make rehearsal FROM=<git ref>` (`rust-check.sh rehearsal`) | manual `rehearsal.yml`, about 3 h |
| **Package** | The `.deb` and the tarball installed on Debian 12, node started as its user | `tests/scripts/deb-test.sh`, `tests/scripts/tarball-test.sh` | `make deb` | no (local only) |

The functional suite keeps shared node/client fixtures in `protocol.rs`.
Its child modules under `tests/protocol/` group namespace isolation and service
negotiation (`namespaces.rs`), signed-time errors and boundaries (`clock.rs`),
exact TCP/gossip wire accounting (`wire.rs`), and search spreading between nodes and worker
admission (`search.rs`).
The split preserves every existing test body and actual loopback assertion;
all files now satisfy the 1000-line size limit without an exception.

The local E2E and memory plateau suites allow 1000 incoming connections per IP group: their
short-lived clients all share loopback and can reach the default cap before idle cleanup. The
default 32 budget is covered separately by real TCP tests in `node/tests/groups.rs`, including pending handshakes,
established connections, close/failure slot reuse, outgoing exemption and composed refusals.
A 100-connection QUIC churn test checks guard reservations and groups return to zero.

Network and memory stages print a concise result through `rust-check.sh`.
The standalone `network-test.py` CLI also uses that contract, including health
checks; `--raw` selects its direct diagnostics. Docker health checks retain logs
in their writable `/tmp/check-output` tmpfs, while the suite retains them in
`/reports/check-output`; neither writes to the read-only checkout. Rust stages
select raw mode internally to retain one owning wrapper. Invalid CLI arguments
fail before DNS or workload setup; `--help` prints the command syntax without
running a suite.
Completed plateau observations retain timestamped per-round RSS for every node,
all first/second-half peaks and failed nodes, the unchanged limits and duration,
and the measured binary SHA-256 in `build/memory-plateau-<unique-id>.json`.
Set `DYAPP_MEMORY_REPORT_DIR` to another writable directory if needed. The report
is saved before the RSS gate raises; too few rounds or an interrupted workload
still fail and do not produce a completed observation. This evidence helps
separate warmup from retained growth; a passing rerun alone proves neither a
root cause nor a fix. The RSS investigation (observed gate failures and open
attribution questions) lives in the tracker under "RSS plateau".

Dispatch `dyappd-rss` with the run ID of a completed main release rehearsal that verified the
daemon packages. It checks the tarball's attestation against that source and extracts the
attested `dyappd`. Four fresh loopback windows run on one x86-64 Ubuntu runner. The two
uninstrumented windows each enforce the existing 300-second, 10% RSS limit. The other two
measure glibc's live allocated bytes and RSS after each workload round, with the preload
applied only to the fixture daemons. Their RSS figures are diagnostic. The workload keeps the
daemon's process protections enabled and runs without a route outside the namespace.

The `dyappd-rss-observations` artifact contains the rehearsal and harness commits, tarball
and binary hashes, glibc/runner information and each window's raw outcome and samples.
Each live-allocation trace is capped at 512 MiB and discarded with the fixture storage.
Glibc samples cover intercepted heap allocations. They do not identify allocation sites,
attribute anonymous mappings directly, or measure allocator overhead and cached freed pages.

For allocation-site attribution, set `rss_symbols=true` when dispatching the release rehearsal,
then `heaptrack=true` when dispatching `dyappd-rss` with that completed rehearsal's run ID.
The rehearsal retains a separate workflow artifact pairing the exact package executable with
the unstripped output of the same link. The runner compares their hashes and ELF build IDs.
The two baseline windows still enforce the standard RSS gate. Heaptrack replaces glibc
profiling in the other two windows and writes a bounded trace per daemon. Each workload round
records the trace boundary. The analyzer compares live bytes by stack after the first and
last measured rounds, before shutdown releases state, and uses the symbol image only for
offline interpretation. The release asset list is unaffected.

On failure, open the retained raw log named by `DETAILS` to identify the failed
protocol assertion or RSS sample, then use the corresponding coverage-map row
to find its implementation. Reproduce with the command in the Layers table;
`bash tests/scripts/rust-check.sh --raw network` (or `memory`) keeps direct diagnostic
output. Fix the underlying assertion or growth before rerunning; do not relax
connection limits or the plateau tolerance to make a regression pass.

## Coverage map

Status: **exists** = a test proves it today; **partial** = proved at a lower layer only;
**gap** = not proved.

### Wire protocol and compatibility

| Behaviour | Layer | Test | Status |
|-----------|-------|------|--------|
| Every request type answers (`info`, publish/get, mailbox put/challenge/fetch/ack) | Functional | `protocol.rs::every_request_type` | exists |
| Same bytes over TCP and QUIC (publish TCP, get QUIC) | E2E | `network-test.py::suite` | exists |
| Undecodable or oversized request closes only its stream; the node answers the next client | Functional | `protocol.rs::bad_input_fails_only_its_request` | exists |
| Unknown or empty request variant → `UNSUPPORTED` | Functional | `protocol.rs::bad_input_fails_only_its_request` | exists |
| Role not served (media, TURN) → `UNSUPPORTED` | E2E | `network_checks.py::media`, `::turn` | exists |
| v1 message, signed profile, config and deny diagnostics stay byte-compatible | Contract | `compatibility.rs` | exists |
| **Mixed versions:** an older released `dyappd` answers a newer request with `UNSUPPORTED` and keeps serving | E2E | — | deferred: [Decisions](#decisions) |

### Profiles and mailboxes

| Behaviour | Layer | Test | Status |
|-----------|-------|------|--------|
| Version order, `STALE` with the stored record, forged payload, tombstone; a tombstone survives one second before its retention cutoff and expires exactly at it | Unit, E2E | `storage/tests/records.rs::signed_profile_versions_and_tombstone`, `service/tests.rs::publish_get_stale_and_errors`, `network-test.py::suite` | exists |
| Profile expires after the owner was last seen; heartbeat keeps it | Unit | `storage.rs::profiles_expire_after_the_owner_was_last_seen`, `service/tests.rs::heartbeat_keeps_the_profile_seen` | exists |
| Mailbox once per id, limits, fetch with challenge, ack, replay and forgery refused | Unit, E2E | `storage.rs::envelopes_once_per_id_limits_and_expiry`, `service/tests/mailbox.rs::mailbox_put_fetch_ack_forged_and_replayed`, `network_checks.py::mailbox` | exists |
| Fetch cursor advances past an unacked head and a deleted cursor row; malformed cursor is refused | Unit, service | `storage/tests/records.rs::paged_fetch_moves_past_unacked_head_and_deleted_cursor`, `service/tests/mailbox.rs::fetch_cursor_advances_and_rejects_malformed_position` | exists |
| Challenge is bound to its connection | Functional | `protocol.rs::challenge_is_bound_to_its_connection` | exists |
| Node info and signed-time failures carry clock hints; valid future boundary keeps prior statuses; non-clock errors remain unhinted | Functional, contract, unit | `protocol/clock.rs::signed_time_failures_keep_clock_hints_over_real_tcp`, `::future_clock_boundary_preserves_valid_request_statuses_over_tcp`, `compatibility.rs::server_clock_hints_keep_fixed_tags_and_legacy_decoding`, `service/clock.rs` | exists |
| On a manual clock: a heartbeat at exactly `CLOCK_SKEW` either way is accepted, one second past is `INVALID` with the node time as hint; after wall-clock jumps of two hours either way the window follows the node clock and stored `last_seen` never moves back; a publish is seen at the node time | Unit | `service/tests/manual_clock.rs::heartbeat_skew_window_follows_the_node_clock` | exists |
| On a manual clock: a profile replica one second short of the TTL keeps the sender's age as `last_seen` and survives the expiry sweep at that instant, then goes a second later; one at the TTL is accepted but never stored | Unit | `service/tests/manual_clock.rs::replica_age_meets_the_profile_ttl_at_the_expiry_cutoff` | exists |
| Watching fetch gets a push | E2E | `network_checks.py::mailbox` | exists |
| Two clients with SQLite stores chat across restarts: an unsent Welcome is retried with its exact bytes, a storage fault at send puts nothing, one at receive shows and acks nothing, and a retried envelope is shown once | Functional | `protocol/chat.rs::durable_chat_survives_restarts_storage_faults_and_retries` | exists |
| Two sessions deliver text, then stage edit and terminal delete offline; after each restart `retry_due` sends the original encrypted write and operation ID, both projections converge, the receiver ACKs all envelopes, and its inbox retains only body digests; wrong-group/author local sends and duplicate delivery cannot change the projection | Functional | `protocol/chat_edits.rs::two_sessions_converge_on_edit_and_terminal_delete` | exists |
| Authenticated edit/delete projection isolates group and author, resolves early operations, rejects conflicting replay, and keeps deletion terminal across restart | Unit | `store/messages/operations/tests.rs::ordered_operations_replay_and_terminal_delete_survive_restart`, `::early_edits_resolve_once_and_discard_pending_text`, `::early_delete_is_terminal_and_pending_budget_is_global` | exists |
| Recipient ACK removes an original from its cooperating mailbox node; re-putting that original after a terminal delete is invisible and re-ACKed | Functional | `protocol/chat_edits.rs::two_sessions_converge_on_edit_and_terminal_delete` | exists |
| A device-signed ACK on one connected node is forwarded and removes the same opaque envelope from cooperating replicas; a replica that misses forwarding can retain it until TTL | Network | `network_checks.py::acked_everywhere`, `service/tests/mailbox.rs::mailbox_put_fetch_ack_forged_and_replayed` | exists |
| When the recipient is offline, the node keeps the original and delete until reconnect and ACK; delete-before-original at the authenticated Store boundary keeps the placeholder and records ACK intent for the late original | Functional, unit | `protocol/chat_edits.rs::offline_recipient_acknowledges_original_and_delete_after_reconnect`, `store/messages/inbound_tests.rs::late_original_after_delete_keeps_placeholder_and_ack_intent` | exists |

### Client recovery matrix

| Failure or recovery point | Expected result | Evidence / next test | Status |
|---|---|---|---|
| Kill before local send transaction commits | No network put and no visible sent message; reopen the previous MLS snapshot | `protocol/chat.rs::durable_chat_survives_restarts_storage_faults_and_retries` | exists |
| Kill after send commit but before node accepts | Restart sends the exact stored signed envelope ID and bytes; local projection stays once | `protocol/chat.rs::durable_chat_survives_restarts_storage_faults_and_retries` | exists |
| Kill after node accepts but before receipt | The outbox remains; a due resend is idempotent at the node and stops only after receipt or expiry | `protocol/chat_edits.rs::two_sessions_converge_on_edit_and_terminal_delete`; add runtime restart wake case | core exists; runtime planned |
| Kill before receive transaction commits | Do not ACK or display; refetch and process from reopened MLS state | `protocol/chat.rs::durable_chat_survives_restarts_storage_faults_and_retries` | exists |
| Kill after receive commit but before ACK | Retry ACK; duplicate envelope neither advances MLS again nor appears twice | `protocol/chat.rs::durable_chat_survives_restarts_storage_faults_and_retries` | core exists |
| ACK request fails after receive commit | Refresh the committed Store projection even if `Session::receive` returns an error before returning its events; retry pending ACK | Add desktop ACK-failure display/restart test | planned |
| Local ACK marker fails after a committed receive and node ACK | Projection remains once, cursor does not advance, restart retries the pending ACK without another event | `protocol/chat_ack_failure.rs::ack_marker_failure_keeps_projection_and_retries_without_duplicate_event` | exists; native CI pending |
| Push disabled, app foregrounded after offline period | Runtime wakes, sends due outbox writes, fetches inbox and retries ACKs without relying on push | Add desktop runtime wake/restart test after active-slot gate | planned |
| Unresolved Gap or unknown owner occupies first page | Keep that ID unacked while reaching a later valid envelope; persist cursor after commits and resume after restart | `protocol/chat_pagination.rs::unresolved_head_does_not_hide_later_mail_after_restart_and_holder_switch` | exists; native CI pending |
| ACK deletion or signal eviction removes the cursor row | The next page still starts strictly after its class/sequence position; a later head pass finds rows inserted behind it | Add node pagination mutation test | planned |
| Catch-up switches node or meets an old node | Clear the node-local cursor and dedupe from the head; an old node with more but no next cursor returns a non-advancing reply error | `protocol/chat_pagination.rs::unresolved_head_does_not_hide_later_mail_after_restart_and_holder_switch`, `client/tests.rs::mailbox_pages_sign_fresh_challenges_and_reject_stalled_cursors` | exists; native CI pending |
| Four single-use KeyPackages consumed or expired | New invites use the published last-resort package; an active owner rotates it before expiry, without changing Peer ID | `protocol/last_resort.rs::invites_work_from_one_last_resort_package_across_lost_replies_and_rotation` | exists; native CI pending |
| Package published after local seal but reply lost | Repeating the same signed publish does not make a consumed package available again; the client repeats the exact saved last-resort record until a node confirms it | `protocol/last_resort.rs::invites_work_from_one_last_resort_package_across_lost_replies_and_rotation`, `storage/keypackages.rs` kept consume mark | exists; native CI pending |
| Profile no longer lists the device | Reject its package and invite until a verified current device list is available; do not silently trust stale state | `service/keypackages.rs` current-device check; add stale-profile recovery test | partial |

The [KeyPackage recovery boundary](../design/client-local-storage.md#keypackage-recovery-boundary)
separates package stock from the existing write-token refill. Platform background
delivery remains opportunistic; the guaranteed retry point is the next foreground
open or resume.

Clock checks cover node replies and `clock_correction.rs` exercises the real startup and signing
paths: two hints cannot install an offset and their signed-time failures request a device-clock
check; the third installs a median and retains generic status semantics. A one-hour-skewed client then
successfully signs heartbeat, direct/conditional keep, media state and attach requests.

### Replication, placement and repair

Media-repair scheduling cursor/window/rolling-hour assertions live in
`src/media_repair/schedule.rs`; transfer and recoverability fixtures live
in `src/media_repair/tests.rs`. Both files meet the source-size limit, with no runtime or
assertion changes.

| Behaviour | Layer | Test | Status |
|-----------|-------|------|--------|
| DHT routing finds every node through a seed | E2E | `network-test.py::network` | exists |
| Profile and mailbox replicas land on the DHT holders; ack forwarding | E2E | `network_checks.py::replicate`, `::acked_everywhere` | exists |
| Without a second holder, profile and mailbox puts answer `FULL` | E2E | `network-test.py::local` | exists |
| A holder offline during a newer publish is repaired by heartbeat | E2E | `network-test.py::profile_repair` | exists |
| Profile repair schedules every replica lookup and prefers a held record only if its version is strictly newer | Unit | `node/tests/replica_mutants.rs::profile_repair_prefers_only_a_strictly_newer_held_record` | exists |
| Three holders with divergent writes heal with an empty late joiner; duplicate out-of-order revival and tombstone delivery converge to the same tombstone within two fixed rounds | Unit, in-process partition | `service/tests/convergence.rs::split_three_holders_heal_with_a_late_joiner_and_tombstone` | exists |
| Churn: replicas skip a stopped node | E2E | `network-test.py::network` (churn) | exists |
| On a manual clock, repair fills gaps once an hour within budget: no early repeat, a new pass at the interval boundary, and no sends after the byte budget is spent | Unit | `node/tests/repair.rs::profile_repair_only_fills_gaps_once_an_hour_within_budget` | exists |

### Media

| Behaviour | Layer | Test | Status |
|-----------|-------|------|--------|
| Keep, put, get; whole copy and Reed–Solomon shards on all holders | Unit, E2E | `service/tests/media.rs::media_*`, `network_checks.py::media_spread` | exists |
| 3 MiB sharded blob readable after losing a node with ≤ 4 shards | E2E | `network-test.py::network` (churn) | exists |
| At the exact data-shard threshold, a replica read schedules no DHT lookups and charges only the reply envelope | Unit | `node/tests/replica_mutants.rs::exact_data_shard_count_completes_and_charges_only_the_reply_envelope` | exists |
| A storage error during a complete shard read returns NotFound with no payload | Unit | `node/tests/replica_mutants.rs::completed_shard_read_reports_not_found_when_blob_storage_fails` | exists |
| Deleted copy or shard restored by repair | E2E | `network-test.py::media_repair` | exists |
| Queued repair inventory drops deny-listed parts and skips a batch when none remain | Unit | `node/replicas/queue.rs::repair_inventory_filters_listed_parts_and_refuses_an_empty_batch` | exists |
| Queued whole and sharded writes keep their own put IDs active; queued reads do not | Unit | `node/replicas/finish.rs::active_puts_keeps_the_ids_of_queued_writes_only` | exists |
| Expiry, keep refresh and startup cleanup | Unit, E2E | `media.rs::*expire*`, `network-test.py::media_retention` | exists |
| Third stream per connection / seventeenth overall rejected before reading | Unit | `p2p-net` `media_permits_*`, `src/lib/media_streams.rs` | exists |

### TURN and relays

| Behaviour | Layer | Test | Status |
|-----------|-------|------|--------|
| TURN node announces itself as a relay provider in the DHT | E2E | `network-test.py::network` | exists |
| Credentials follow coturn's `use-auth-secret` scheme | E2E | `network_checks.py::turn` | exists |
| coturn allocates with the node's credentials and refuses a wrong password | E2E Docker | `network_checks.py::turn` (`relay=True`) | exists, local only: [Decisions](#decisions) |

### Search

| Behaviour | Layer | Test | Status |
|-----------|-------|------|--------|
| Publish, query and get; a claim below `search.min_profile_pow_bits` is `INVALID` with the required bits, a forged one `DENIED` | Unit | `service/tests/search.rs::search_publish_query_get`, `::search_profile_pow`, `::search_pow_hint_is_specific_to_insufficient_difficulty` | exists |
| A search heartbeat needs a daily proof: missing, weak or another day `INVALID`, forged `DENIED`, cached once confirmed, limits checked before Argon2id | Unit | `service/tests/search.rs::search_heartbeat_pow`, `::heartbeat_just_before_midnight_passes`, `pow.rs::caches_confirmed_proofs_only` | exists |
| A published profile reaches another search node over its gossip topic; a named network serves search on its own topics | Functional | `protocol/search.rs::search_profile_spreads_between_nodes`, `protocol/namespaces.rs::named_node_serves_profile_search_and_configured_gossip_topics` | exists |
| A `search.topics` subset is refused on the public network | Unit | `config/validation.rs` | exists |
| Catch-up asks two distinct mesh peers per topic and skips the update limit | Unit | `node/tests.rs::catch_up_asks_two_distinct_peers_per_topic`, `search/lifecycle.rs::catch_up_skips_the_update_limit`, `service/tests/search.rs::search_peers_sync_on_their_own_budget` | exists |
| Query conditions, place `in` and the scan budget (`partial`); busy workers answer `RATE_LIMITED` without stalling the node | Unit, Functional | `search/query.rs::query_filters_place_in_and_budget`, `protocol/search.rs` | exists |
| The derived digest is rebuilt on open; expiry and inventory pages | Unit | `search.rs::digest_rebuilt_on_open`, `search/lifecycle.rs::expiry_and_inventory`, `search/digest.rs` | exists |
| A lost `profiles-idx.db` is refilled by catch-up between real nodes | E2E | — | missing |

### Abuse limits and resources

| Behaviour | Layer | Test | Status |
|-----------|-------|------|--------|
| Per-peer rate limit: burst passes, rest `RATE_LIMITED`, and a clean restart preserves the refill deadline | Unit, Functional, E2E | `rate_limit.rs`, `protocol/limits.rs::request_limit_survives_node_restart_until_its_original_deadline`, `network-test.py::network` (flood) | exists |
| Strikes ban until quiet; group and sender quotas | Unit | `rate_limit.rs::strikes_ban_until_quiet`, `service/tests/mailbox.rs::group_and_sender_quotas_and_bans` | exists |
| On a manual clock: a bucket refills at the quota rate (denied 1 ms before, allowed at the edge), the ban ends exactly at its length, the byte rate resets at the wall second, and wall-clock jumps of hours either way neither refill buckets nor lift bans | Unit | `rate_limit.rs::bucket_refills_at_the_quota_rate_on_monotonic_time`, `::strikes_ban_until_quiet`, `::traffic_window_is_the_wall_second` | exists |
| Production code reads time only through `clock.rs`; files not yet migrated keep a shrinking budget of direct reads | Lint | `tests/scripts/check-clock.py` | exists; migration in progress |
| Connections over the count limit are refused | Functional | `protocol.rs::connections_over_the_limit_are_refused` | exists |
| Fine IP group shares 32 pending/established incoming slots; outgoing exempt; failure/close/composed refusal frees slots; QUIC churn drains | Real TCP/QUIC, unit | `node/tests/groups.rs::incoming_group_caps_pending_tcp_and_releases_failed_handshakes`, `::incoming_group_caps_established_tcp_but_exempts_outgoing_and_releases_close`, `::composed_peer_limit_refusal_does_not_leak_incoming_group_reservation`, `::quic_churn_releases_incoming_groups`, `p2p-net/src/incoming_groups.rs` | exists |
| Fine groups of one coarse group (/24s in a /16, /48s in a /32) share ten times the group budget; the coarse group is computed from the connection's IP | Unit | `service/tests.rs::fine_groups_of_one_coarse_group_share_ten_times_the_budget`, `node/tests.rs::ip_groups_mask_the_prefix` | exists |
| Connections over the memory share are refused | Functional | `protocol.rs::connections_over_the_memory_limit_are_refused` | exists |
| Idle nodes drain: nothing pending, no watch, no entry of a closed connection (`node state` on SIGHUP) | E2E | `network-test.py::drained` | exists |
| Resident memory levels off under repeated load (second-half peak ≤ first-half peak + 10 %) | Memory plateau | `network-test.py::plateau` | exists, local only |
| Full stores and byte rate refuse requests | Unit | `service/tests/mailbox.rs::full_stores_and_byte_rate_refuse_requests` | exists |

### Deny lists

| Behaviour | Layer | Test | Status |
|-----------|-------|------|--------|
| Operator deny list refuses a peer or IP group without a strike | Unit | `service/tests/mailbox.rs::deny_list_refuses_without_strikes` | exists |
| Received signed lists are verified and only newer ones kept | Unit | `deny.rs::received_lists_are_checked_and_only_newer_ones_kept` | exists |
| A running node refuses a listed mailbox after SIGHUP, and a listed IP group until it is removed | E2E | `network-test.py::deny_mailbox`, `::deny_group` | exists |
| A shared signed list reaches an accepting node (`dyappd deny received`) | E2E | `network-test.py::shared_deny` | exists |
| Operator CLI reports empty/populated stores without creating missing databases, adds local deny entries idempotently, and displays received lists without applying them | CLI integration | `tests/cli.rs::status_reports_absent_and_populated_stores_without_creating_missing_databases`, `::deny_cli_add_is_idempotent_and_received_lists_are_not_locally_applied` | exists |
| CLI help and incomplete options leave storage untouched | CLI integration | `tests/cli.rs::help_and_incomplete_options_do_not_create_stores` | exists |
| The packaged node reloads a deny entry within 10 seconds; root may not touch the stores | Package | `deb-test.sh` | exists, local only |
| The packaged node is not dumpable and its unit sets `LimitCORE=0` | Package | `deb-test.sh` | exists, local only |
| The packaged node starts from a key piped by `keygen -` into its credential directory; the unit loads `node.key` encrypted | Package | `deb-test.sh` | exists, local only |
| The node key comes from `storage.key`, a credential or `storage.dir`; a credential's mode is not checked, a key file's is | Unit | `config.rs` | exists |
| Keygen never publishes a partial key or replaces an existing path; write/sync failures are retryable, a complete key without `node.id` recovers even with data, and corrupt keys remain untouched | Unit, fault injection | `config/tests.rs::keygen_recovers_only_a_valid_file_backed_key_without_id`, `::keygen_persistence_faults_leave_a_retryable_or_complete_identity`, `::atomic_publication_never_exposes_partial_or_replaced_files` | exists |
| `dyappd probe-key` validates a stopped copy's key against its peer ID without changing files or opening a listener | CLI integration | `tests/cli.rs::probe_key_checks_a_stopped_copy_without_changing_files` | exists |

### Storage and configuration

| Behaviour | Layer | Test | Status |
|-----------|-------|------|--------|
| Data survives reopen and restart | Unit, E2E | `storage.rs::data_survives_reopen`, `network-test.py::media_retention` | exists |
| Media rename syncs the parent and new ancestors before metadata; sync/SQL failures leave no stored accounting, and reopen clears accounting for a missing file and requests reupload | Unit, fault injection | `media/tests.rs::directory_sync_covers_new_ancestors_before_metadata_commit`, `::directory_sync_failure_leaves_no_durable_metadata_and_retry_succeeds`, `::database_failure_after_sync_does_not_publish_blob_metadata`, `::reopen_clears_missing_blob_accounting_and_requests_reupload` | exists |
| A restarted node keeps its peer ID | E2E | `network-test.py::profile_repair`, `::media_retention` | exists |
| SIGTERM stops the node without a handler; SQLite WAL keeps committed data | — | — | accepted: [Decisions](#decisions) |
| The package installs on Debian 12, runs as `dyappd` and removes cleanly | Package | `deb-test.sh` | exists, local only |
| Debian 12's `systemd-analyze verify` prints nothing for the packaged unit | Package | `deb-test.sh` | exists, local only |
| Install and upgrade warn about a link-local nameserver in `/etc/resolv.conf` and stay quiet otherwise | Package | `deb-test.sh` | exists, local only |
| The tarball installs by hand on Debian 12 as in the manual; `status` tells the running node from the stopped one | Package | `tarball-test.sh` | exists, local only |
| Each store file (profiles, messages, media, deny, search index) newer than the binary is refused with its name and format, and its bytes stay unchanged | Unit | `storage.rs::a_newer_store_file_is_refused_and_left_untouched` | exists |
| The current bootstrap reopens the six v0.0.1 stores materialized from pinned SQL, preserving signed records, media contents, deny entries and search counts | Unit | `storage/released_tests.rs::published_bootstrap_databases_reopen_with_signed_records_intact` | exists |
| Mailbox pages left unacked before a restart come back once from the old cursor and from the head; acked pages stay gone | Unit | `storage/tests/records.rs::unacked_mailbox_pages_resume_after_reopen_without_loss_or_duplicates` | exists |
| A half-done repair window resumes after reopen | Unit | `media_repair/tests/ancestry/recovery.rs::resume_after_reopen` | exists |
| A restart keeps the highest complete search generation and drops an unfinished later one | Unit | `search/generations.rs::rebuild_switches_and_restart_keeps_the_highest_complete_generation` | exists |
| SQL failures during profile replication, either mailbox acknowledgement delete, media keep projection and search activation roll back every write and preserve reads after reopen; full and read-only stores report write errors | Unit, fault injection | `storage/tests/faults.rs`, `media/keeps/tests.rs::a_mid_projection_failure_rolls_back_record_references_and_bytes`, `media_ownership.rs::failed_archive_rolls_back_projection_before_any_file_removal`, `search/generations.rs::activation_replay_failure_keeps_the_serving_generation_after_reopen`, `::activation_commit_failure_keeps_the_serving_generation_after_reopen` | exists |
| A child-process abort after an injected acknowledgement-delete failure leaves both envelopes available after reopen; power loss during a SQLite commit is not simulated | Unit, fault injection | `storage/tests/faults.rs::mailbox_ack_crash_rolls_back_on_reopen` | exists |
| Received deny lists and local entries survive a restart; a list that is not newer is still refused after it | Unit | `deny.rs::received_lists_are_checked_and_only_newer_ones_kept` | exists |
| A Unix daemon stopped by SIGTERM preserves an active request budget and its refill deadline; restart refuses the request until that deadline | Protocol | `limits/sigterm.rs::daemon_sigterm_saves_a_charged_request_budget`, `limits.rs::request_limit_survives_node_restart_until_its_original_deadline` | exists |
| The replication cursor restarts by rescanning the store | Unit | `republish/tests.rs::cursor_resumes_and_wraps` | accepted: ADR 0008 |
| Maintenance frees pages in bounded steps | Unit | `storage.rs::maintenance_frees_pages_in_bounded_steps`, `maintenance.rs` | exists |
| Config precedence file < env < CLI; unknown keys fail; node key bound to the data | Unit, Property | `config.rs` | exists |
| Stopped-node snapshot writer copies required files and SQLite WAL/journal to a private new directory with sorted SHA-256 records; unsafe source paths fail | Python unit | `test_backup_bootstrap.py` | exists; updater integration planned |
| Independent verifier rejects missing/extra files, bad hashes and unsafe manifest paths | Python unit | `test_verify_bootstrap_backup.py` | exists |
| SQLite restore probe copies DB/WAL to a disposable directory, rejects hot journals and corrupt stores without changing the snapshot | Python unit | `test_probe_bootstrap_sqlite.py` | exists |
| Restore preflight checks key against saved peer ID on a separate copy, decrypts age recovery evidence with the pinned real `age` CLI and restores committed WAL data; absent/wrong key or identity, tampered ciphertext, missing `age` executable or corrupt file fails closed | Python unit, Rust CLI | `test_probe_bootstrap_backup.py`, `probe_key_checks_a_stopped_copy_without_changing_files` | exists; updater integration planned |
| Update preflight holds `dyappd.lock`, refuses a running node, too little free space, a missing recovery key, a corrupt store or a key that does not match the saved peer ID, and leaves live storage unchanged | Python unit | `test_preflight_bootstrap_update.py` | exists; updater integration planned |
| Restore holds `dyappd.lock`, re-probes the snapshot, refuses a running node, a corrupt or another node's snapshot and too little space before touching live storage, and swaps in the restored copy while keeping the failed store | Python unit | `test_restore_bootstrap.py` | exists |
| Migrated-store rollback is rehearsed: a new binary migrates and fails to start, restore brings back the snapshot's data and identity, writes after the snapshot are lost and the migrated store is kept aside | Fault test | `test_restore_bootstrap.py::test_failed_migrated_update_is_rehearsed_end_to_end` | exists |

### Concurrent writers

Each store serializes its calls on one SQLite connection, so a seeded schedule of whole calls
covers every interleaving the node can produce. The property tests check each schedule against a
reference model; proptest prints the failing schedule and keeps its seed under `build/`.

| Behaviour | Layer | Test | Status |
|-----------|-------|------|--------|
| Mailbox puts, retried puts, paged fetches, acks, explicit-time expiry, reopen and rolled-back inserts interleave: no acked envelope comes back, an envelope stored for a whole pass appears in it, and tokenless byte counters equal row sums after every step | Property | `storage/tests/interleavings.rs::mailbox_writers_interleave_without_lost_or_revived_envelopes` | exists |
| A reused mailbox sequence number can move a new envelope behind a mid-pass cursor; it arrives on the next pass from the head, which the client starts after every last page | Property | `storage/tests/interleavings.rs::mailbox_writers_interleave_without_lost_or_revived_envelopes` | accepted: delayed, not lost |
| Profile publish, replica apply, repair, tombstone and reopen interleave: the stored version never goes back, the newest revision wins, nothing replaces a tombstone and last-seen keeps its maximum | Property | `storage/tests/interleavings.rs::profile_publish_replica_repair_and_tombstone_interleave` | exists |
| KeyPackage upload, retried upload, last-resort rotation, allocation and reopen interleave: each ordinary package is handed out once, the last-resort one only when none is left | Property | `storage/tests/interleavings.rs::keypackage_upload_retry_rotation_and_allocation_interleave` | exists |
| Eight senders allocate on threads while the owner re-uploads and rotates: 20 ordinary packages go out exactly once each, then the newest last-resort one | Unit | `storage/tests/interleavings.rs::concurrent_allocations_hand_out_each_ordinary_package_once` | exists |
| Search puts, tombstones and queries land before, during and after a generation rebuild and its switch: versions never go back, queries see the newest live versions and the digest stays consistent | Property | `search/interleavings.rs::index_writes_queries_and_a_rebuild_interleave` | exists |
| Conditional media ancestry stages, retries, applies, reopens and rolls back against a cursor model: only complete ancestry replaces live ownership, and pending/history/live byte accounting matches stored rows and files after every step | Property | `media_ownership.rs::conditional_ancestry_reopen_and_rollback_match_model` | exists |
| The operator edits the deny list on its own connection while the node reloads and answers media requests; after the edits one reload serves exactly the final list | Property | `node/tests/deny_media.rs::operator_edits_and_node_reloads_interleave` | exists |

## Mutation review

The counts below are the missed-mutant baseline from `mutants.yml` run 43715673690, not a claim
about the current tree. Replace them only from a newer mutation CI artifact. Every non-equivalent
case needs a named regression test or a blocking follow-up; equivalent exclusions and their reasons
live in `.cargo/mutants.toml`.

| Module | Baseline missed | Review disposition |
|--------|----------------:|--------------------|
| `node/replicas*` | 72 | `node::tests::replica_mutants` and `node::replicas::{puts,finish,queue}` cover pending maps, repair admission, queue dispatch, shard placement and read completion, including allocation of the next read ID and its exact deadline under a fixed service clock; repair scheduling stops at its exact deadline, pending reads return as soon as the exact reconstruction threshold is met, and shard sends charge only the request envelope; scoped mutation CI verifies the remainder |
| `rate_limit.rs` | 7 | Existing quota/pruning/ban boundaries plus `memory_sample_expires_exactly_at_its_deadline` |
| `replication.rs` | 3 | Existing shard-count boundaries plus an invalid manifest-hash length assertion |
| `search/generation.rs` | 10 | Generation cleanup/stamp/pool/newcomer/size boundaries; disjoint `OpenFlags` XOR excluded; retry success, persistent failure and pool reuse pinned by deterministic open-failure tests; scoped mutation CI verifies the three guards |
| `service/mailbox.rs` | 9 | Source-group persistence, exact inventory and signal limits, tokened/tokenless isolation, existing cursor and quota tests |
| `service/media/keeps.rs` | 12 | Pure condition/receipt validation plus current clock/version/hash boundaries; the baseline conditional age guard no longer exists |
| `service/media/replicas.rs` | 1 | `attachment_admits_the_exact_future_clock_boundary` |

## Decisions

Each accepted gap has a trigger that reopens it.

1. **Mixed versions** wait for the first release tag: there is no older released `dyappd` to run.
   Reopen at the first tag, with that binary in the test image.
2. **coturn allocation** stays local (`make test-integration`); CI runs the loopback suite with the
   TURN credential check only. Reopen when TURN configuration or coturn changes, or a relay fails
   in operation.
3. **Memory under multi-node load and a 24-hour soak** are rejected as too long. The drain check
   (CI) and the 5-minute plateau (local) replace them. Reopen on memory-growth reports from
   operation.
4. **SIGTERM** has no handler: the process ends, SQLite rolls back an open transaction and keeps
   committed data. Reopen if a stop loses committed data.
5. **Time-driven behaviour** (profile expiry, hourly repair, keep expiry) stays covered by unit
   tests and aged fixture rows. A gated test mode with a controllable clock was analysed and
   deferred: no agreed check needs it, and the clock is read in many places.
6. **Functional-layer clients**: `protocol.rs` uses in-process libp2p clients; `dyappd`'s client
   commands are exercised by the network suite. Accepted as enough.

## Sign-off

Accepted by the project owner on 2026-10-12 with the decisions above.
