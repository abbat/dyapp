//! Search service tests.
use super::*;

/// A profile carrying a solved proof of work for `bits`.
fn proven(id: &Identity, mut profile: Profile, bits: u32) -> SignedRecord {
    profile.pow_nonce = dyapp_profile::solve(&id.public_key(), bits, 0, 100_000).unwrap();
    profile.pow_bits = bits;
    profile.sign(id)
}

/// Applies a gossip message, running its proof-of-work check inline as the node does off
/// the loop.
fn gossip(s: &Service, data: &[u8]) -> Verdict {
    match s.search_gossip(data) {
        Verdict::Pow(check) if s.pow.check(&check) => s.search_gossip(data),
        Verdict::Pow(_) => Verdict::Reject,
        verdict => verdict,
    }
}

/// Runs deferred work inline, as the node does in `spawn_blocking`.
pub(in crate::service) fn search_as(
    s: &Service,
    peer: &Peer,
    request: search_request::Request,
) -> SearchResponse {
    let index = s.search.clone().unwrap();
    let request = SearchRequest {
        request: Some(request),
    };
    match s.search(peer, request).unwrap() {
        Search::Reply(reply) => reply,
        Search::Query(q) => run_query(&index, &q, s.config.search.max_scan_rows).unwrap(),
        Search::Get(keys) => {
            let reply = run_get(&index, &keys).unwrap();
            let bytes = reply.records.iter().map(Message::encoded_len).sum();
            if s.charge_get(peer, bytes) {
                reply
            } else {
                search_reply(Status::RateLimited)
            }
        }
        Search::Pow(check, request) => {
            let ok = s.pow.check(&check);
            s.search_pow_done(peer, &request, ok).unwrap()
        }
    }
}

fn search(s: &Service, request: search_request::Request) -> SearchResponse {
    search_as(s, &peer("p"), request)
}

fn search_status(response: &SearchResponse) -> Status {
    Status::try_from(response.status).unwrap()
}

fn beat(identity: &Identity, version: u64, time: u64) -> SignedRecord {
    let beat = proto::Heartbeat {
        time,
        version,
        ..Default::default()
    };
    identity.sign(Domain::Heartbeat, beat.encode_to_vec())
}

#[test]
fn search_publish_query_get() {
    let manual = crate::clock::Manual::at(1_800_000_000);
    let (_s_test_dir, s) = search_service_with_clock(manual.clock());
    let id = Identity::try_generate().unwrap();
    let record = proven(
        &id,
        Profile {
            version: 1,
            birth_year: Some(1993),
            birth_month: Some(1),
            birth_day: Some(1),
            country: "DE".into(),
            ..Profile::default()
        },
        2,
    );
    let r = search(&s, search_request::Request::Publish(record.clone()));
    assert_eq!(search_status(&r), Status::Ok);
    let newer = proven(
        &id,
        Profile {
            version: 2,
            ..Profile::default()
        },
        2,
    );
    let r = search(&s, search_request::Request::Publish(newer));
    assert_eq!(search_status(&r), Status::RateLimited);
    assert_eq!(r.retry_after, crate::search::UPDATE_SECONDS.unsigned_abs());
    check_search_queries(&s);
    check_search_get_and_heartbeat(&s, &id, record);
    check_search_info(&s);
}

#[test]
fn publication_retry_window_follows_the_owner_across_transport_peers() {
    let manual = crate::clock::Manual::at(1_800_000_000);
    let (_test_dir, service) = search_service_with_clock(manual.clock());
    let owner = Identity::try_generate().unwrap();
    let publish_as = |peer, version| {
        let profile = Profile {
            version,
            ..Profile::default()
        };
        search_as(
            &service,
            peer,
            search_request::Request::Publish(proven(&owner, profile, 2)),
        )
    };
    let first = Peer {
        id: "first".into(),
        group: "group-a".into(),
        coarse: "coarse-a".into(),
    };
    let second = Peer {
        id: "second".into(),
        group: "group-b".into(),
        coarse: "coarse-b".into(),
    };
    assert_eq!(search_status(&publish_as(&first, 1)), Status::Ok);

    let window = crate::search::UPDATE_SECONDS.unsigned_abs();
    manual.advance(std::time::Duration::from_secs(window - 1));
    let refused = publish_as(&second, 2);
    assert_eq!(search_status(&refused), Status::RateLimited);
    assert_eq!(refused.retry_after, 1);
    manual.advance(std::time::Duration::from_secs(1));
    assert_eq!(search_status(&publish_as(&second, 2)), Status::Ok);
}

fn check_search_queries(s: &Service) {
    let q = proto::SearchQuery {
        conditions: vec![proto::Condition {
            field: crate::search::BIRTH_AGE,
            op: proto::Op::Range.into(),
            ints: vec![19_921_025, 19_931_025],
            strings: vec![],
        }],
        limit: 0,
        ..Default::default()
    };
    let r = search(s, search_request::Request::Query(q.clone()));
    assert_eq!(r.hits.len(), 1);
    assert_eq!(r.next_cursor, None);
    assert_eq!(r.applied, vec![crate::search::BIRTH_AGE]);
    check_search_cursor(s, q, &r);
    check_search_condition_limits(s);
}

fn check_search_cursor(s: &Service, q: proto::SearchQuery, r: &SearchResponse) {
    let first_page = proto::SearchQuery {
        cursor: Some(Vec::new()),
        ..q.clone()
    };
    let page = search(s, search_request::Request::Query(first_page));
    assert_eq!(page.hits, r.hits);
    assert_eq!(page.next_cursor, Some(Vec::new()));
    let malformed = proto::SearchQuery {
        cursor: Some(vec![1; 39]),
        ..q
    };
    let refused = search(s, search_request::Request::Query(malformed));
    assert_eq!(search_status(&refused), Status::Invalid);
    assert_eq!(r.index_version, crate::search::INDEX_VERSION);
}

fn check_search_condition_limits(s: &Service) {
    let mut countries = vec!["other".to_owned(); 15];
    countries.push("DE".into());
    let in_query = |strings| {
        search_request::Request::Query(proto::SearchQuery {
            conditions: vec![proto::Condition {
                field: 4,
                op: proto::Op::In.into(),
                ints: vec![],
                strings,
            }],
            ..Default::default()
        })
    };
    let r = search(s, in_query(countries.clone()));
    assert_eq!(r.hits.len(), 1);
    countries.push("extra".into());
    let r = search(s, in_query(countries));
    assert_eq!(search_status(&r), Status::Invalid);
    let bad = proto::SearchQuery {
        conditions: vec![proto::Condition::default(); 33],
        limit: 0,
        ..Default::default()
    };
    let r = search(s, search_request::Request::Query(bad));
    assert_eq!(search_status(&r), Status::Invalid);
}

fn check_search_get_and_heartbeat(s: &Service, id: &Identity, record: SignedRecord) {
    let get = |keys| search_request::Request::Get(proto::SearchGet { keys, puzzle: None });
    let key = r_key(s);
    let r = search(s, get(vec![key.clone()]));
    assert_eq!(r.records, vec![record]);
    assert_eq!(
        search_status(&search(s, get(vec![vec![0; 31]]))),
        Status::Invalid
    );
    assert_eq!(
        search_status(&search(s, get(vec![key; 51]))),
        Status::Invalid
    );
    let now = s.clock.unix_secs();
    let r = search(s, search_request::Request::Heartbeat(beat(id, 1, now)));
    assert_eq!(search_status(&r), Status::Ok);
    let r = search(
        s,
        search_request::Request::Heartbeat(beat(id, 1, now - 3_600)),
    );
    assert_eq!(search_status(&r), Status::Invalid);
}

fn check_search_info(s: &Service) {
    let info = s.info();
    assert!(info.roles.contains(&proto::Role::Search.into()));
    assert_eq!(info.search_fields, SEARCH_FIELDS);
    // A field clients cannot check is never offered to users, so listing one is a bug.
    assert!(SEARCH_FIELDS
        .iter()
        .all(|&f| dyapp_p2p_net::search_results::checkable(f)));
    assert_eq!(info.max_search_profile_bytes, 64 << 10);
    assert_eq!(info.min_profile_pow, 2);
    assert!(info
        .capabilities
        .contains(&proto::Capability::SearchPuzzle.into()));
    let (_heartbeat_test_dir, heartbeat) = service();
    assert_eq!(
        heartbeat.info().capabilities,
        [i32::from(proto::Capability::ProfileHeartbeat)]
    );
    let (_store_only_test_dir, mut store_only) = service();
    store_only.config.roles = vec![Role::Store];
    store_only.config.search.min_profile_pow_bits = 11;
    assert_eq!(store_only.info().min_profile_pow, 11);
    store_only.config.search.min_profile_pow_bits = 0;
    assert_eq!(store_only.info().min_profile_pow, 0);
    assert_eq!(store_only.info().search_fields, [] as [u32; 0]);
}

/// The key of the one profile with birth year 1993.
fn r_key(s: &Service) -> Vec<u8> {
    let q = proto::SearchQuery {
        conditions: vec![proto::Condition {
            field: crate::search::BIRTH_AGE,
            op: proto::Op::Range.into(),
            ints: vec![19_921_025, 19_931_025],
            strings: vec![],
        }],
        limit: 0,
        ..Default::default()
    };
    search_as(s, &peer("key"), search_request::Request::Query(q)).hits[0]
        .key
        .clone()
}

#[test]
fn search_puzzle_under_load() {
    let (_s_test_dir, s) = search_service();
    s.puzzle.set_bits(12);
    let me = peer("me");
    let query = |puzzle| {
        let request = SearchRequest {
            request: Some(search_request::Request::Query(proto::SearchQuery {
                puzzle,
                ..proto::SearchQuery::default()
            })),
        };
        s.search(&me, request).unwrap()
    };
    let Search::Reply(r) = query(None) else {
        panic!("no puzzle asked")
    };
    assert_eq!(search_status(&r), Status::Puzzle);
    assert_eq!(r.puzzle_bits, 12);
    let challenge: [u8; 16] = r.puzzle_challenge.try_into().unwrap();
    assert_eq!(s.info().puzzle_challenge, challenge.to_vec());
    let solution = proto::Puzzle {
        challenge: challenge.to_vec(),
        nonce: crate::puzzle::solve(&challenge, &me.id, 12),
    };
    assert!(matches!(query(Some(solution.clone())), Search::Query(_)));
    // The node consumes it on admission; a replay and another peer are asked again.
    s.puzzle.consume(&me.id, &solution);
    assert!(matches!(query(Some(solution.clone())), Search::Reply(_)));
    let get = SearchRequest {
        request: Some(search_request::Request::Get(proto::SearchGet {
            keys: vec![],
            puzzle: Some(solution),
        })),
    };
    let Search::Reply(r) = s.search(&peer("other"), get).unwrap() else {
        panic!()
    };
    assert_eq!(search_status(&r), Status::Puzzle);
    // Search nodes are never asked.
    let sync = peer("sync");
    s.search_peer(&sync.id, true);
    let request = SearchRequest {
        request: Some(search_request::Request::Query(proto::SearchQuery::default())),
    };
    assert!(matches!(
        s.search(&sync, request).unwrap(),
        Search::Query(_)
    ));
}

fn publish_request(record: SignedRecord) -> SearchRequest {
    SearchRequest {
        request: Some(search_request::Request::Publish(record)),
    }
}

#[test]
fn search_network_accepts_records_above_local_send_limit_and_bounds_the_network() {
    let (_s_test_dir, mut s) = search_service();
    s.config.search.max_profile_bytes = 4096;
    s.config.search.min_profile_pow_bits = 0;
    let owner = Identity::try_generate().unwrap();
    let profile = Profile {
        version: 1,
        ..Default::default()
    };
    let record = padded_profile(&owner, &profile, 8192);
    check_large_profile_publish(&s, &record);
    let newer = padded_profile(
        &owner,
        &Profile {
            version: 2,
            ..profile.clone()
        },
        8192,
    );
    assert_eq!(s.search_apply(&newer).unwrap(), Caught::Stored);
    let profile = Profile {
        version: 3,
        ..profile
    };
    let over = padded_profile(&owner, &profile, SEARCH_ACCEPT_BYTES);
    assert!(over.encoded_len() > SEARCH_ACCEPT_BYTES);
    assert_eq!(
        gossip(&s, &publish_request(over.clone()).encode_to_vec()),
        Verdict::Ignore
    );
    assert_eq!(s.search_apply(&over).unwrap(), Caught::Dropped);
    let overhead = over.encoded_len() - over.payload.len();
    let exact = padded_profile(&owner, &profile, SEARCH_ACCEPT_BYTES - overhead);
    assert_eq!(exact.encoded_len(), SEARCH_ACCEPT_BYTES);
    assert_eq!(s.search_apply(&exact).unwrap(), Caught::Stored);
}

fn check_large_profile_publish(s: &Service, record: &SignedRecord) {
    let response = search(s, search_request::Request::Publish(record.clone()));
    assert_eq!(
        (
            response.status,
            response.max_bytes,
            response.required_pow_bits
        ),
        (i32::from(Status::TooLarge), 4096, 0)
    );
    let response = s
        .search_pow_done(&peer("key"), &publish_request(record.clone()), true)
        .unwrap();
    assert_eq!(
        (response.status, response.max_bytes),
        (i32::from(Status::TooLarge), 4096)
    );
    assert_eq!(
        gossip(s, &publish_request(record.clone()).encode_to_vec()),
        Verdict::Accept
    );
}

#[test]
fn low_pow_heartbeat_does_not_refresh_or_remove_the_stored_record() {
    let (_s_test_dir, mut s) = search_service();
    s.config.search.min_profile_pow_bits = 0;
    let owner = Identity::try_generate().unwrap();
    let record = Profile {
        version: 1,
        ..Default::default()
    }
    .sign(&owner);
    assert_eq!(
        search(&s, search_request::Request::Publish(record.clone())).status,
        i32::from(Status::Ok)
    );
    let key = dyapp_identity::key_hash(&owner.public_key());
    let index = s.search.clone().unwrap();
    let before = heartbeat_counters(&index, &key);
    s.config.search.min_profile_pow_bits = 2;
    let heartbeat = beat(
        &owner,
        1,
        crate::clock::Clock::system().timestamp().unsigned_abs(),
    );
    check_weak_heartbeat(&s, &index, &key, record, &heartbeat, before);
    check_other_heartbeats(&s);
    s.config.search.min_profile_pow_bits = 0;
    assert_eq!(
        search(&s, search_request::Request::Heartbeat(heartbeat)).status,
        i32::from(Status::Ok)
    );
    assert_eq!(heartbeat_counters(&index, &key).2, before.2 + 1);
}

fn heartbeat_counters(index: &SearchIndex, key: &[u8; 32]) -> (i64, i64, i64) {
    index
        .reader()
        .unwrap()
        .query_row(
            "SELECT `heartbeat`, `beat_day`, `beats` FROM `key` WHERE `key` = ?",
            [&key[..]],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .unwrap()
}

fn check_weak_heartbeat(
    s: &Service,
    index: &SearchIndex,
    key: &[u8; 32],
    record: SignedRecord,
    heartbeat: &SignedRecord,
    before: (i64, i64, i64),
) {
    let from = peer("weak-heartbeat");
    let response = search_as(
        s,
        &from,
        search_request::Request::Heartbeat(heartbeat.clone()),
    );
    assert_eq!(
        (
            response.status,
            response.required_pow_bits,
            response.server_time
        ),
        (i32::from(Status::Invalid), 2, 0)
    );
    assert!(!s.reputation.banned(&from.id));
    let data = SearchRequest {
        request: Some(search_request::Request::Heartbeat(heartbeat.clone())),
    }
    .encode_to_vec();
    assert_eq!(s.search_gossip(&data), Verdict::Ignore);
    assert_eq!(heartbeat_counters(index, key), before);
    assert_eq!(index.records(&[*key], usize::MAX).unwrap(), vec![record]);
}

fn check_other_heartbeats(s: &Service) {
    let unknown = Identity::try_generate().unwrap();
    let response = search(
        s,
        search_request::Request::Heartbeat(beat(
            &unknown,
            1,
            crate::clock::Clock::system().timestamp().unsigned_abs(),
        )),
    );
    assert_eq!(
        (response.status, response.required_pow_bits),
        (i32::from(Status::NotFound), 0)
    );
    let strong = Identity::try_generate().unwrap();
    let record = proven(
        &strong,
        Profile {
            version: 1,
            ..Default::default()
        },
        2,
    );
    assert_eq!(
        search(s, search_request::Request::Publish(record)).status,
        i32::from(Status::Ok)
    );
    assert_eq!(
        search(
            s,
            search_request::Request::Heartbeat(beat(
                &strong,
                1,
                crate::clock::Clock::system().timestamp().unsigned_abs()
            ))
        )
        .status,
        i32::from(Status::Ok)
    );
}

#[test]
fn search_pow_hint_is_specific_to_insufficient_difficulty() {
    let (_s_test_dir, s) = search_service();
    let owner = Identity::try_generate().unwrap();
    let weak = Profile {
        version: 1,
        ..Default::default()
    }
    .sign(&owner);
    let response = search(&s, search_request::Request::Publish(weak.clone()));
    assert_eq!(
        (
            response.status,
            response.required_pow_bits,
            response.server_time
        ),
        (
            i32::from(Status::Invalid),
            s.config.search.min_profile_pow_bits,
            0
        )
    );
    let malformed = Profile::default().sign(&owner);
    let response = search(&s, search_request::Request::Publish(malformed));
    assert_eq!(
        (
            response.status,
            response.required_pow_bits,
            response.max_bytes
        ),
        (i32::from(Status::Invalid), 0, 0)
    );
    let mut forged = weak;
    forged.payload.push(0);
    let response = search(&s, search_request::Request::Publish(forged));
    assert_eq!(
        (response.status, response.required_pow_bits),
        (i32::from(Status::Denied), 0)
    );
}

#[test]
fn search_refusals_and_gossip() {
    let (_unsupported_test_dir, unsupported_service) = service();
    let unsupported = unsupported_service
        .search(&peer("p"), SearchRequest::default())
        .unwrap();
    assert!(matches!(unsupported, Search::Reply(r) if search_status(&r) == Status::Unsupported));
    let (_s_test_dir, s) = search_service();
    let unknown = s.search(&peer("p"), SearchRequest::default()).unwrap();
    assert!(matches!(unknown, Search::Reply(r) if search_status(&r) == Status::Unsupported));
    let id = Identity::try_generate().unwrap();
    let mut forged = Profile {
        version: 1,
        ..Profile::default()
    }
    .sign(&id);
    forged.payload.push(0);
    let r = search(&s, search_request::Request::Publish(forged.clone()));
    assert_eq!(search_status(&r), Status::Denied);
    let big = Profile {
        version: 1,
        place: "x".repeat(1000),
        interests: vec!["y".repeat(900); 80],
        ..Profile::default()
    }
    .sign(&id);
    let r = search(&s, search_request::Request::Publish(big));
    assert_eq!(search_status(&r), Status::TooLarge);
    let wrap = |r: SignedRecord| {
        SearchRequest {
            request: Some(search_request::Request::Publish(r)),
        }
        .encode_to_vec()
    };
    assert_eq!(gossip(&s, &wrap(forged)), Verdict::Reject);
    assert_eq!(gossip(&s, b"junk"), Verdict::Reject);
    let good = proven(
        &id,
        Profile {
            version: 1,
            ..Profile::default()
        },
        2,
    );
    assert_eq!(gossip(&s, &wrap(good.clone())), Verdict::Accept);
    assert_eq!(gossip(&s, &wrap(good)), Verdict::Ignore);
    s.traffic.add(s.config.limits.bytes_per_second);
    let q = proto::SearchQuery::default();
    let r = search(&s, search_request::Request::Query(q));
    assert_eq!(search_status(&r), Status::RateLimited);
}

#[test]
fn search_profile_pow() {
    // One strike bans, so both a missing strike and a given one are visible.
    let (_s_test_dir, mut s) = service_with(|l| {
        l.bytes_per_second = 1 << 20;
        l.strikes_to_ban = 1;
    });
    s.config.roles.push(Role::Search);
    s.config.search.min_profile_pow_bits = 2;
    let index = SearchIndex::open(&s.config.storage.search_path(), &s.config.search);
    s.search = Some(Arc::new(index.unwrap()));
    let id = Identity::try_generate().unwrap();
    let v1 = || Profile {
        version: 1,
        ..Profile::default()
    };
    let publish = |who: &str, r: SignedRecord| {
        search_status(&search_as(
            &s,
            &peer(who),
            search_request::Request::Publish(r),
        ))
    };
    // Below the minimum: INVALID, no strike.
    assert_eq!(publish("weak", proven(&id, v1(), 1)), Status::Invalid);
    assert!(!s.reputation.banned("weak"));
    // A 20-bit claim at nonce 0 holds with probability 2^-20: DENIED and a strike.
    let forged = Profile {
        pow_bits: 20,
        ..v1()
    };
    assert_eq!(publish("liar", forged.sign(&id)), Status::Denied);
    assert!(s.reputation.banned("liar"));
    // Valid: OK; the tombstone keeping the same proof needs no Argon2.
    let good = proven(&id, v1(), 2);
    assert_eq!(publish("good", good.clone()), Status::Ok);
    let (checks, _) = s.pow.take_counts();
    assert!(checks >= 1);
    let nonce = dyapp_profile::verify(&good).unwrap().profile.pow_nonce;
    let tomb = Profile::tombstone(2, nonce, 2).sign(&id);
    assert_eq!(s.search_apply(&tomb).unwrap(), Caught::Stored);
    assert_eq!(s.pow.take_counts(), (0, 0));
    // Gossip: below the minimum is ignored, a forged proof rejected.
    let wrap = |r: SignedRecord| {
        SearchRequest {
            request: Some(search_request::Request::Publish(r)),
        }
        .encode_to_vec()
    };
    let other = Identity::try_generate().unwrap();
    assert_eq!(s.search_gossip(&wrap(v1().sign(&other))), Verdict::Ignore);
    let lie = Profile {
        pow_bits: 20,
        ..v1()
    };
    assert_eq!(gossip(&s, &wrap(lie.sign(&other))), Verdict::Reject);
    assert_eq!(gossip(&s, &wrap(proven(&other, v1(), 2))), Verdict::Accept);
}

#[test]
fn search_peers_sync_on_their_own_budget() {
    let (_s_test_dir, s) = search_service();
    let id = Identity::try_generate().unwrap();
    let record = proven(
        &id,
        Profile {
            version: 1,
            ..Profile::default()
        },
        2,
    );
    search(&s, search_request::Request::Publish(record));
    let newer = proven(
        &id,
        Profile {
            version: 2,
            ..Profile::default()
        },
        2,
    );
    // Inside 10 minutes: catch-up skips the update limit.
    assert_eq!(s.search_apply(&newer).unwrap(), Caught::Stored);
    let key = search_key(&SearchRequest {
        request: Some(search_request::Request::Publish(newer.clone())),
    })
    .unwrap();
    let sync = peer("sync");
    s.search_peer(&sync.id, true);
    let get = |peer: &Peer| {
        let keys = vec![key.to_vec()];
        search_as(
            &s,
            peer,
            search_request::Request::Get(proto::SearchGet { keys, puzzle: None }),
        )
    };
    // Far past the client budget of `requests_per_second`.
    for _ in 0..1_000 {
        assert_eq!(get(&sync).records, vec![newer.clone()]);
    }
    let client = peer("client");
    assert!((0..1_000).any(|_| search_status(&get(&client)) == Status::RateLimited));
    check_search_inventory(&s, &sync, &key);
    check_search_digest(&s, &sync, &key);
    check_sync_rate_limits(&s, &sync, &get);
}

fn check_search_inventory(s: &Service, sync: &Peer, key: &[u8; 32]) {
    let inventory = |topic, before| {
        let request = InventoryRequest {
            topic,
            after: vec![],
            before,
        };
        s.search_inventory(sync, request).unwrap()
    };
    let topic = crate::search::topic(key);
    let have = inventory(topic, vec![]).have;
    assert_eq!(have[0].key, key.to_vec());
    assert_eq!(status_of(inventory(16, vec![]).status), Status::Invalid);
    assert_eq!(inventory(topic, key.to_vec()).have.len(), 0);
    let mut above = *key;
    above[31] = above[31].wrapping_add(1);
    assert_eq!(
        inventory(topic, above.to_vec()).have.len(),
        usize::from(above[31] != 0)
    );
    assert_eq!(
        status_of(inventory(topic, vec![0; 33]).status),
        Status::Invalid
    );
}

fn check_search_digest(s: &Service, sync: &Peer, key: &[u8; 32]) {
    let digest = |topic, bucket| {
        s.search_digest(sync, DigestRequest { topic, bucket })
            .unwrap()
    };
    let topic = crate::search::topic(key);
    let top = digest(topic, None);
    assert_eq!(status_of(top.status), Status::Ok);
    assert_eq!(top.hashes.len(), 256);
    assert!(top.hashes.iter().all(|hash| hash.len() == 32));
    let bucket = crate::search::slot(key) >> 8;
    assert_eq!(
        top.hashes.iter().position(|hash| *hash != [0; 32]),
        Some(bucket as usize)
    );
    let sub = digest(topic, Some(bucket));
    assert_eq!(sub.hashes.len(), 256);
    assert_eq!(
        sub.hashes.iter().filter(|hash| **hash != [0; 32]).count(),
        1
    );
    assert_eq!(status_of(digest(16, None).status), Status::Invalid);
    assert_eq!(status_of(digest(0, Some(256)).status), Status::Invalid);
    let (_none_test_dir, none_service) = service();
    let none = none_service.search_digest(sync, DigestRequest::default());
    assert_eq!(status_of(none.unwrap().status), Status::Unsupported);
}

fn check_sync_rate_limits(s: &Service, sync: &Peer, get: &impl Fn(&Peer) -> SearchResponse) {
    crate::rate_limit::fresh_second();
    s.search_sync
        .add(u64::from(s.config.maintenance.io_mb_per_s) << 20);
    assert_eq!(search_status(&get(sync)), Status::RateLimited);
    let request = InventoryRequest {
        topic: 0,
        after: vec![],
        before: vec![],
    };
    assert_eq!(
        status_of(s.search_inventory(sync, request).unwrap().status),
        Status::RateLimited
    );
    let digest = s.search_digest(sync, DigestRequest::default()).unwrap();
    assert_eq!(status_of(digest.status), Status::RateLimited);
    s.search_peer(&sync.id, false);
    assert!(!s.search_peers.lock().unwrap().contains(&sync.id));
}

fn beat_with(id: &Identity, time: u64, day: u32, nonce: u64, bits: u32) -> SignedRecord {
    let beat = proto::Heartbeat {
        time,
        version: 1,
        pow_nonce: nonce,
        pow_bits: bits,
        pow_day: day,
    };
    id.sign(Domain::Heartbeat, beat.encode_to_vec())
}

/// A search service with one indexed profile of `id` and 2-bit profile and heartbeat proofs.
fn beat_service(id: &Identity) -> (dyapp_test_support::TestDir, Service) {
    let (s_test_dir, mut s) = service_with(|l| {
        l.bytes_per_second = 1 << 20;
        l.strikes_to_ban = 1;
    });
    s.config.roles.push(Role::Search);
    s.config.search.min_profile_pow_bits = 2;
    s.config.search.min_heartbeat_pow_bits = 2;
    let index = SearchIndex::open(&s.config.storage.search_path(), &s.config.search);
    s.search = Some(Arc::new(index.unwrap()));
    let v1 = Profile {
        version: 1,
        ..Profile::default()
    };
    let r = search(&s, search_request::Request::Publish(proven(id, v1, 2)));
    assert_eq!(search_status(&r), Status::Ok);
    (s_test_dir, s)
}

#[test]
fn search_heartbeat_pow() {
    let id = Identity::try_generate().unwrap();
    let (_test_dir, s) = beat_service(&id);
    let send = |who: &str, r: SignedRecord| {
        search_status(&search_as(
            &s,
            &peer(who),
            search_request::Request::Heartbeat(r),
        ))
    };
    let now = crate::clock::Clock::system().timestamp().unsigned_abs();
    let day = u32::try_from(now / 86_400).unwrap();
    let nonce = dyapp_profile::solve_heartbeat(&id.public_key(), day, 2, 0, 100_000).unwrap();
    let other = dyapp_profile::solve_heartbeat(&id.public_key(), day - 1, 2, 0, 100_000).unwrap();
    s.pow.take_counts();
    // Missing, too weak or for another day: INVALID, no strike, no Argon2.
    assert_eq!(send("none", beat(&id, 1, now)), Status::Invalid);
    assert_eq!(
        send("weak", beat_with(&id, now, day, nonce, 1)),
        Status::Invalid
    );
    assert_eq!(
        send("old", beat_with(&id, now, day - 1, other, 2)),
        Status::Invalid
    );
    assert!(!s.reputation.banned("none") && !s.reputation.banned("old"));
    assert_eq!(s.pow.take_counts(), (0, 0));
    // A 20-bit claim at nonce 0 holds with probability 2^-20: DENIED and a strike.
    assert_eq!(
        send("liar", beat_with(&id, now, day, 0, 20)),
        Status::Denied
    );
    assert!(s.reputation.banned("liar"));
    // Valid: OK; the same proof again is cached.
    assert_eq!(send("good", beat_with(&id, now, day, nonce, 2)), Status::Ok);
    s.pow.take_counts();
    assert_eq!(
        send("good", beat_with(&id, now + 1, day, nonce, 2)),
        Status::Ok
    );
    assert_eq!(s.pow.take_counts(), (0, 0));
    // Past the day limit: RATE_LIMITED before any proof check, even a forged one.
    assert_eq!(
        send("good", beat_with(&id, now, day, 0, 20)),
        Status::RateLimited
    );
    assert_eq!(s.pow.take_counts(), (0, 0));
}

#[test]
fn heartbeat_just_before_midnight_passes() {
    let id = Identity::try_generate().unwrap();
    let (_test_dir, s) = beat_service(&id);
    let day = u32::try_from(crate::clock::Clock::system().timestamp() / 86_400).unwrap() + 1;
    let now = i64::from(day) * 86_400 + 86_370;
    let nonce = dyapp_profile::solve_heartbeat(&id.public_key(), day, 2, 0, 100_000).unwrap();
    let record = beat_with(&id, now.unsigned_abs(), day, nonce, 2);
    assert!(matches!(
        s.beat_search_at(&record, now).unwrap(),
        Applied::Pow(c) if c.day == Some(day)
    ));
    let check = PowCheck {
        key: id.public_key(),
        nonce,
        bits: 2,
        day: Some(day),
    };
    assert!(s.pow.check(&check));
    assert!(matches!(
        s.beat_search_at(&record, now).unwrap(),
        Applied::Done
    ));
}
