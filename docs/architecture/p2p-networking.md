# P2P Networking Architecture

## Current code

`rust/p2p-net` builds a [rust-libp2p](https://github.com/libp2p/rust-libp2p) 0.57 node
([ADR 0008](../decisions/0008-sybil-and-eclipse-defences.md)). `build_swarm(keypair, mode)` returns a
`Swarm` with the settings below. `build_configured_swarm(keypair, SwarmOptions)` accepts the
mode, connection limits, stream cap, memory limit, search role and protocol namespace; `dyappd` uses it.
`build_swarm` and `build_limited_swarm` retain their existing interfaces and delegate to it.
Default options use `Mode::Auto`, no connection or memory cap, 100 streams and no search role.

`SwarmOptions.wire` shares one `Arc<WireBytes>` across all protobuf codecs; bootstrap uses
`node::swarm_with_wire` with the same instance as `Service.wire`. Legacy swarm constructors
create their own counters. Codecs count the received frame length after successful protobuf
decoding (including unknown fields), and the encoded length after a complete write. Malformed,
oversized, interrupted reads and partial/failed writes contribute no completed frame. Media
clones share the permit pool and counters, but never a held permit. Unknown protocols handled
by this codec use `other`; Kademlia, transport overhead and gossip control traffic are excluded.
`take()` resets the per-slot incoming/outgoing counters; simultaneous additions belong to this
or the next interval. Bootstrap counts delivered gossip payloads and successful application
publishes separately under `gossip`, and reports interval counts in the hourly `wire_bytes` field.

`SwarmOptions.incoming_groups` optionally enables `IncomingGroupLimits::new(max, ipv4_prefix,
ipv6_prefix)`: a positive connection budget shared by pending and established incoming
connections. It groups the first remote IP by masks 0..32 and 0..128; IPv4-mapped IPv6 stays
IPv6 here, while the node's request groups treat it as IPv4. Non-IP endpoints share one bounded group.
A slot survives handshake completion and is released on handshake failure, a refusal by any
composed behaviour, or connection close. Outgoing connections are exempt.
`IncomingGroupGuard::take_denied()` reads and resets refusals; `active_connections()` and
`active_groups()` expose the current reservations and groups for lifecycle diagnostics.
Legacy constructors leave this optional guard disabled. Bootstrap enables it with `limits.max_connections_per_ip_group`
(default 32) and the fine request-group masks. Deterministic callback and real TCP tests verify
pending/established admission, cleanup on failure/close, composed refusals and outgoing exemption.
`network.distinct_outbound_groups` does not disable this inbound guard.

`Behaviour.endpoints` (`Endpoints`) maps each open connection to its remote IP; `ip(connection)`
returns it, `None` for a non-IP endpoint or a closed connection. Below DNS the transport reports
the resolved address a dial reached as an address change before any substream of the connection
runs, so a dial by DNS name records the IP that answered; kad likewise keeps resolved addresses
in its buckets. IPv4-mapped IPv6 is recorded as IPv4. QUIC connection migration is not reported,
so a migrated connection keeps its first IP.

| Part | Setting |
|------|---------|
| Transports | QUIC (`/udp/<port>/quic-v1`) and TCP with Noise and Yamux |
| Kademlia | protocol `/dyapp/kad`, in-memory record store |
| identify | protocol `/dyapp`, agent version `dyapp`; tells peers their observed address. It announces only the global listen addresses, or all of them when none is global. `dyappd` routes a same-IP listen address from the connection's remote endpoint immediately; other claimed addresses require a one-address, peer-ID-pinned successful probe. Node/search DHT membership still requires the corresponding protocol and node-ID proof of work. Both DHTs filter inbound records; dyappd stores no remote DHT values or search providers, and keeps a store-DHT provider only when every advertised address matches a live connection IP of that provider. |
| AutoNAT | v1, as client and server; confirms external addresses. While it reports the node private, the node listens on a relay circuit (below) |
| Dialing | Happy Eyeballs (RFC 8305), libp2p smart dial: every address of a peer is dialled, QUIC before TCP and IPv6 before IPv4; IPv4 starts 250 ms after IPv6 on public addresses, 30 ms on private ones, and the first connection wins. A failed IPv6 dial does not start IPv4 sooner, and an IPv6 failure is not remembered, so every dial tries IPv6 again |
| Connection setup | 10 s for each accepted or dialled direct/relay connection, including protocol upgrades; `listen_on` itself is not timed out |
| Idle connections | closed after 60 s |
| Limits | connection limits (none by default), 100 concurrent streams per connection and protocol |

`Mode::Auto` makes the node a DHT server only once it has a confirmed external address (from AutoNAT
or `Swarm::add_external_address`); until then it is a DHT client. `Mode::Client` never serves DHT
queries; mobile apps use it.

The keypair is the node's transport key, separate from the user's identity key
([ADR 0006](../decisions/0006-transport-keys-separate-from-identity.md)).

The unit test starts a server on QUIC loopback and checks that a client adds it to its routing
table.

**Joining.** The transports resolve DNS names, so a `/dns/` address dials like an IP one and
tries the resolved addresses in turn. `dyappd` takes `host:port` or `host:port/<peer ID>` seeds
and dials each over `/tcp/<port>` and `/udp/<port>/quic-v1`. An optional peer ID appends
`/p2p/<id>` to both addresses and rejects a different transport key; mismatches are logged at
warn. Plain seeds still learn the ID on connect. Bad peer IDs and raw multiaddrs are refused at
startup. Clients parse the same rows (`dyapp_p2p_net::seed`) and check them before activating
them with `dyapp_client::seeds::check`: from a throwaway key, never the identity key, each row
is connected, invalid, a duplicate, unreachable, a wrong pin, or a wrong network (the node's
identify version differs). `join` dials every seed and adds
the cached peers (`.../p2p/<id>` addresses) to the routing table; Kademlia then bootstraps on its
own. `known_peers` lists the routing table for the cache. `dyappd` reads seeds from the
`seeds` config key and keeps the cache in `<storage.dir>/peers`, written hourly with store
maintenance, so a restart joins without any one seed. The last 3 distinct peers it dialled
that answered identify as Kademlia servers with the ID proof of work are its anchors, saved
hourly to `<storage.dir>/anchors` and dialled first on the next start, before the cache fills
the routing table and before the seeds, so an attacker who floods the cache does not decide the
first peers. Maintenance replaces both snapshots even when the corresponding set is empty. The
first write waits one maintenance interval for startup connections to identify. Startup anchor
addresses enter the new snapshot only after the current run confirms them. The node dials seeds
on every maintenance run (the first at start) and every 5 minutes while its routing table is empty. A unit
test joins through a seed, then joins a second swarm from the first one's cache alone.

Client applications keep a separate installation-scoped `node-cache-<network>` file, outside every
identity database. A successfully decoded protocol response adds the node's absolute Peer ID and
pinned multiaddress; explicit seed rows and their TCP/QUIC order are always tried first. Only when
no seed answers do `seed_connections::{first_cached,reachable_cached}` try at most four cached
candidates under the existing 30-second operation budget. Fallback revalidates the pinned Peer ID,
node-ID proof of work and expected identify network before returning the connection; ordinary
response validation remains mandatory. The cache has at most 128 endpoints, eight per IP group and
two addresses per Peer ID. New endpoints enter memory immediately, while dirty snapshots are flushed
atomically at most once per 60 seconds; exit can lose hints not yet flushed. Existing
entries are not rewritten on every response, writes are best effort, and corrupt storage never
prevents explicit seeds from working. Cache order is
shuffled before fallback so file order alone does not choose the first peer.

The endpoint cache stores no latency, fault, health or reputation score and no account identifier.
Membership is only an untrusted discovery hint: after restart every cached node enters the existing
health policy as a cold candidate. This preserves the in-memory work-to-rule/Italian-strike defence
and its rolling-cost challenger replacement instead of carrying manipulated reputation across
restarts. Multi-group Sybil flooding can still deny fallback availability; it cannot bypass Peer ID,
network or protocol validation.

## Search load-puzzle hints

`Node` treats each puzzle hint as untrusted input. Only a 16-byte challenge and 1–12 leading zero
bits are accepted, with difficulty rejected before changing challenge state. A connection retains
only the current and previous challenges, their monotonic observation times and their next nonces.
The current window is 60 seconds and the previous window is 120 seconds; an unknown challenge can
become current only after the 60-second rotation window. State never crosses connections.

The solver runs on a blocking worker through the shared `Cancellation` primitive, with cancellation
on drop and the existing 30-second operation timeout. A repeated `PUZZLE` response is an explicit
refusal rather than another solver loop. Protocol messages and their version are unchanged.

### Why

Local observation windows avoid an extra `info` request and bound stale/future hints without
trusting a server timestamp. The first observed challenge is necessarily approximate, so the
server's consumed `(peer, nonce)` set remains the final replay guard; a fresh nonce per attempt and
one explicit retry preserve that protection without hiding a rejection.

**Routing defences** ([ADR 0008](../decisions/0008-sybil-and-eclipse-defences.md)). Lookups use
disjoint query paths. Kademlia inserts nothing on its own (`BucketInserts::Manual`): every peer,
whether dialled, found by a lookup, cached or announced by identify, goes through `add_peer`.
It refuses a peer whose ID lacks the proof of work: SHA-256 of the peer ID bytes must start with
`ID_POW_BITS` (22) zero bits, overridable per process by `set_id_pow_bits` for test networks.
Such a peer is still served but never routed to, and `dyappd` sends it no replica.
`generate_pow_keypair` searches a key on every CPU. `add_peer` also refuses a peer when its bucket already holds 2 peers of the same IP group, or the table
holds 10. An IP group is an IPv4 /24, an IPv6 /48, or one DNS name. With
`set_distinct_groups` on (the default) a bucket also takes at most one peer per /16 (IPv6 /32,
or one DNS name), so the peers Kademlia dials for one key range sit in distinct networks;
`dyappd` sets it from `network.distinct_outbound_groups`. Call `route` on every swarm
event so that the peers Kademlia finds routable reach the filter. A full bucket keeps its
connected peers: libp2p tests before it evicts, dialling the oldest disconnected peer and
replacing it with the new one only if it is still disconnected after 60 s, so long-lived peers
stay in it. The search Kademlia (`/dyapp/search-kad`) inserts the same way through
`add_search_peer`: the same proof of work and limits, counted in its own table. Unit tests
check the limits. Identify addresses on another IP require a successful peer-ID-pinned dial before routing.
Real three-peer TCP tests check that a forged identify address stays out of both DHT routing
answers, a reachable alternative address appears after the authenticated probe, a forged
provider is not returned from either DHT, and a local search provider remains discoverable.
The simultaneous, failed and stale connection-ID cases have focused node admission tests.
Outbound probe traffic is bounded by the [dial guard](#dial-filtering), with its documented
policy exceptions.

Each client dial or request has a 15-second deadline. One replica-discovery or sequential failover
chain has a 30-second total budget; discovery returns holders already collected, and failover returns
a typed timeout without discarding existing fault scores.

Mailbox, linked-device, profile, search and media operations use the
[sufficient-node selection policy](../design/node-selection.md) for bounded health pools, weighted
load distribution, circuit recovery and seeded exploration. Desktop and UniFFI callers retain the
policy in the active identity/network context. Observed desktop/Android/iOS resume moves open circuits
to half-open through real subsequent operations, without probe traffic. Existing in-memory
penalties remain for delivery receipts and compatibility; no policy state is persisted by default.

Not implemented yet:

- Only `dyappd` runs the node, serving `/dyapp/node`, `/dyapp/profile`, `/dyapp/mailbox`,
  `/dyapp/mailbox-push` and, with the media role, `/dyapp/media`
  ([bootstrap](bootstrap.md#served-protocol)); `dyappd`'s client commands are the only client, and the FFI does
  not expose `p2p-net`.
- Local reputation lives in `dyappd`, not here ([bootstrap](bootstrap.md#rate-limiting)).
- Every swarm carries the circuit relay v2 client and DCUtR, and `SwarmOptions::relay` turns
  on the relay hop protocol with its limits; a p2p-net test connects two peers without
  listeners through a relay and exchanges a request. `dyappd` serves the hop protocol under its
  `relay` role ([relay rationale](#why-peers-use-circuit-relay-v2)).
  `AutoRelay` wraps AutoNAT and remembers peers it dialled directly whose identify lists the hop
  protocol. While AutoNAT reports the node private, it listens on
  `<relay address>/p2p/<relay>/p2p-circuit` through one of them, and identify announces the
  circuit address. When that listener closes it tries the next relay; a relay that closed one
  returns only on a new connection. A public status removes the listener. Circuit addresses
  never enter either DHT and are not probed as claims. A dial to a peer adds a circuit through
  every connected relay but that peer; smart dial starts circuits after the private and public
  direct addresses (250 ms later when public ones exist) and before DNS-only ones.
- No seed list is built in: operators set `seeds` themselves; a client with no configured network or cached candidates does not join on its own.

## Why peers use circuit relay v2

Peers behind NAT can reach a public node for store-and-forward, but two such peers may
need a third peer to coordinate a direct connection. Circuit relay v2 gives DCUtR that path
and keeps a route available where the NAT cannot be punched. Short, bounded reservations
and circuits cap the operator's bandwidth and connection costs. Circuit addresses stay out
of the DHT. Peer IP limits see the relay IP, and Identify still applies the named-network
boundary after a circuit connects. Video uses its own [WebRTC and TURN path](video.md).

## Dial filtering

`DialFilter::new(Vec<IpNet>)` describes denied outgoing IP ranges; its empty default allows
all addresses. It examines the first IP component anywhere in a multiaddress and treats
IPv4-mapped IPv6 as IPv4. `DenyDial<T>` refuses a denied dial before calling the inner
transport and counts refusals; clones share the counter and `take_denied()` resets it.
Listening, inbound transport events and allowed dials are delegated unchanged.

`SwarmOptions::dial_filter` (empty by default) puts `DenyDial` around the combined QUIC and TCP
transport, outside the dial guard and beneath DNS, so a name resolving into a denied range is
refused on its resolved address and a refused dial takes no guard slot. A DNS-only address has
no IP for the predicate itself. `dyappd` builds the filter from `network.deny_dial` (default:
cloud metadata and link-local ranges, `169.254.0.0/16`, `fe80::/10`, `fd00:ec2::254/128`,
`100.100.100.200/32`; `[]` turns it off; an entry that is no CIDR fails startup) and applies it
whether or not `guard_dials` is on; the hourly status reports its refusals as `denied_dials`.

`DialGuard::new(enabled)` also provides shared outbound attempt state. `admit(address, now)`
returns a non-cloneable `DialSlot`: at most four concurrent attempts per IPv4 /24 or IPv6 /48,
and new attempts are refused after ten actual failures younger than 60 seconds. IPv4-mapped
addresses share IPv4 groups. Dropping a slot releases it; `fail(now)` records an actual error
and releases it once. Success and cancellation add no failure. `cleanup(now)` removes expired
histories across all groups while retaining live slots; completions need not enter in time order.
Refusals are shared by clones and reset with `take_denied()`.

The IP policy refuses 0/8, 10/8, 100.64/10, 127/8, 169.254/16, 172.16/12, 192.0.0/24,
192.168/16, 198.18/15 and 224/3; IPv6 unspecified/loopback/multicast, fc00::/7, fe80::/10 and
64:ff9b::/96. Mapped IPv4 follows its IPv4 policy. These are the specified ranges, not a complete
IANA global-unicast classifier. Missing-IP addresses pass; disabled mode bypasses IP and group
checks. This switch does not disable the separate peer-proof gate.
`GuardDial::new(inner, guard)` implements the attempt lifetime around one combined transport.
A policy refusal returns `MultiaddrNotSupported` without calling the inner dial; immediate and
future errors record one failure, while completion or dropping an unpolled/pending future frees
its slot once. Listening, listener removal and inbound events are delegated unchanged.
`PowGate::new(guard)` refuses pending outbound attempts whose known peer ID lacks the current
node-ID proof of work and adds to the shared refusal count. Unknown peer IDs pass; inbound and
established connections are unchanged. It contributes no extra dial addresses or swarm actions.
So a request to a disconnected weak peer fails with `DialFailure`, while the same peer, once
connected inbound, gets requests on that connection.
`SwarmOptions::dial_guard` wires both: the swarm builder composes QUIC or TCP (Noise, Yamux)
into one transport, wraps it in `GuardDial` and only then adds DNS, so the guard sees every
resolved IP rather than the name; the same guard backs a `PowGate` in the behaviour. `dyappd`
always passes a guard, enabled by `network.guard_dials` (default `true`; test networks on
loopback or private addresses turn it off, which keeps the peer-proof gate). Clients pass `None`
and dial unguarded. The hourly node status reports `throttled_dials`, the refusals of both since
the preceding line.

## Why the node protocol uses libp2p

Clients and nodes exchange generated protobuf requests and replies over libp2p, using
one protocol ID per service. The transport authenticates the peer key. Operations on an
identity's data also require a record signed by that identity. WebRTC carries call media
and uses node-operated TURN when needed. Libp2p finds the relay nodes.

A parallel REST API would duplicate transport, authentication and test coverage. gRPC
requires HTTP/2, which the libp2p request-response streams do not provide. Phone wake-up
and traffic obfuscation are separate capabilities outside this protocol.
`python3 -B tests/scripts/check-node-service.py` rejects production web-framework dependencies
and listeners in bootstrap, while allowing the operational metrics listener, test fixtures and
the dedicated WebRTC/TURN paths.

## Protocol namespaces

Network names prevent an accidental cross-network seed from merging the DHT,
gossip and stored data. They are public labels. Secret-based alternatives such
as libp2p pnet or a Noise prologue would require distributing and protecting a
shared secret. Pnet also excludes QUIC. A name inside each request would
require decoding before rejection, so the boundary is enforced by protocol
negotiation and Identify.

`Protocols::public()` describes the existing public IDs and gossip defaults.
`Protocols::new(name)` validates at most 64 printable ASCII bytes, with no leading or
trailing space; empty means public, and case is preserved. Named IDs use
`/dyapp/net-<ns>/<protocol>`, where `ns` is the first eight bytes of
SHA-256(`dyapp/network/` || name) in hex. The identify version is `/dyapp/net-<ns>`,
the gossip prefix is `/dyapp/net-<ns>/meshsub`, and search topics are
`/dyapp/net-<ns>/profiles/<n>`. `all()` lists the eleven served protocol IDs, `/dyapp/digest`
included.

The value type and name validation are implemented. `ProtoCodec::with_protocols(Arc<Protocols>)`
uses exact configured IDs for the media frame limit and stable wire counter slots; clones share
the namespace, counters and permit pool, without a held permit. The default remains public.
Foreign IDs get the control frame cap and `other` counter slot, regardless of their suffix.
`SwarmOptions.protocols` shares the namespace with codecs, identify, both Kademlia behaviours
and all request-response IDs. A named network also sets the gossipsub negotiation prefix;
public options leave its default unchanged. Legacy constructors remain public. Real TCP tests
verify advertised IDs, the identify version, and 2 MiB media frames in both directions.
`node::swarm_with_protocols` and `Service.protocols` share the configured IDs for node
identify/Kademlia role checks and search subscription/publication topics. A named-node TCP test
covers profile/search RPCs, named gossip delivery and fixed wire labels. `dyappd` builds one
`Protocols` from `network.name` and passes it to both; legacy node constructors remain public.
Real TCP tests cover named/public in both directions and two different names:
node/profile/mailbox/media/search/inventory/digest negotiation fails with `UnsupportedProtocols`, and
gossip reports `GossipsubNotSupported`; no application payload is counted. Noise/TCP connections and
common libp2p identify/AutoNAT protocols can still operate.
`network.name` is parsed from file/env/CLI and validated with the same rules, defaulting to
empty. `NodeConfig::bind_network` binds `storage.dir` to one network through the `network`
marker file (the name, no newline), written by `keygen` or at the first start and never
replaced ([bootstrap](bootstrap.md#storage-network)). `dyappd` checks the marker after loading the node
key and before opening any store. `dyappd info` and the other client commands speak the
network of their config's `network.name` and fail on an invalid name.
`tests/scripts/network-test.py --local` checks a named node: keygen writes the marker, a client of the
same name is served, a public client is not, and a public start on its storage is refused.
After identify a node disconnects a peer whose `protocol_version` differs from its own and adds
it to no DHT and no anchor list ([protocol namespaces](#protocol-namespaces)): `warn` with
the address when it dialled that peer (a seed or anchor of another network), `debug` otherwise;
the peer's version is logged escaped and cut to 80 bytes.

## Out of scope for the first release

- **Node list distribution:** each operator writes the seeds their node starts from
  (`seeds` in the config, optionally pinned as `host:port/<peer ID>`; a node with another key is
  refused, see [threat model](../security/threat-model.md#mitm-and-key-verification)). How node
  lists reach operators or clients (a list built into the client, DNS seed names) is not
  designed for the first release.

## Planned

- **Addresses:** link-local addresses are not announced. A host whose IPv6 does not work is
  remembered for a while, so its dials go straight to IPv4.
- **Search and storage:** served by bootstrap nodes over libp2p request-response protocols
  ([Bootstrap](bootstrap.md)). Profiles are public signed records
  ([ADR 0003](../decisions/0003-public-signed-profile-encrypted-private-data.md)); search filters
  are described in [ADR 0012](../decisions/0012-private-p2p-interactions.md).
- **Security:** Noise authenticates the transport key; MLS carries end-to-end keys and user
  authentication ([ADR 0005](../decisions/0005-openmls-end-to-end-encryption.md)). Direct
  connections reveal IP addresses to the other peer by design ([Privacy](../security/privacy.md)).
