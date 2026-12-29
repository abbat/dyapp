//! Mailbox, deny-list, inventory, quota and rate-limit tests.
use super::*;

fn mailbox(
    service: &Service,
    nonce: &mut Option<[u8; 32]>,
    request: mailbox_request::Request,
) -> MailboxResponse {
    let sender = if matches!(
        request,
        mailbox_request::Request::ReplicaPut(_) | mailbox_request::Request::Inventory(_)
    ) {
        replica_peer("replica")
    } else {
        peer("p")
    };
    let request = MailboxRequest {
        request: Some(request),
    };
    service.mailbox(&sender, nonce, request).unwrap()
}

fn challenge(service: &Service, nonce: &mut Option<[u8; 32]>) -> Vec<u8> {
    let request = mailbox_request::Request::Challenge(proto::ChallengeRequest {});
    mailbox(service, nonce, request).nonce
}

fn fetch(device: &Identity, nonce: Vec<u8>) -> mailbox_request::Request {
    let fetch = proto::Fetch {
        nonce,
        ..proto::Fetch::default()
    };
    mailbox_request::Request::Fetch(device.sign(Domain::MailboxFetch, fetch.encode_to_vec()))
}

pub(super) fn mailbox_status(response: &MailboxResponse) -> Status {
    Status::try_from(response.status).unwrap()
}

fn fetch_from(
    service: &Service,
    device: &Identity,
    nonce: &mut Option<[u8; 32]>,
    cursor: Vec<u8>,
) -> MailboxResponse {
    let request = proto::Fetch {
        nonce: challenge(service, nonce),
        limit: 1,
        cursor,
        ..Default::default()
    };
    mailbox(
        service,
        nonce,
        mailbox_request::Request::Fetch(device.sign(Domain::MailboxFetch, request.encode_to_vec())),
    )
}

#[test]
fn group_fetch_uses_a_bearer_topic_cursor_without_deleting_messages() {
    let (_service_test_dir, service) = service_with(|_| {});
    let sender = Identity::try_generate().unwrap();
    for n in [1u8, 2] {
        let envelope = proto::Envelope {
            id: vec![n; 16],
            mailbox: vec![9; 32],
            ciphertext: vec![n],
            ..Default::default()
        };
        let signed = sender.sign(Domain::Envelope, envelope.encode_to_vec());
        let response = mailbox(&service, &mut None, mailbox_request::Request::Put(signed));
        assert_eq!(mailbox_status(&response), Status::Ok);
    }
    let read = |after_seq| {
        mailbox(
            &service,
            &mut None,
            mailbox_request::Request::GroupFetch(proto::GroupFetch {
                topic: vec![9; 32],
                after_seq,
                limit: 1,
            }),
        )
    };
    let first = read(0);
    assert_eq!(mailbox_status(&first), Status::Ok);
    assert_eq!(first.envelopes.len(), 1);
    assert!(first.more);
    assert_eq!(first.next_seq, 1);
    let second = read(first.next_seq);
    assert_eq!(mailbox_status(&second), Status::Ok);
    assert_eq!(second.envelopes.len(), 1);
    assert!(!second.more);
    assert_ne!(first.envelopes, second.envelopes);
    assert_eq!(service.store.envelope_ids(&[9; 32], 10).unwrap().len(), 2);
    let invalid = mailbox(
        &service,
        &mut None,
        mailbox_request::Request::GroupFetch(proto::GroupFetch {
            topic: vec![9; 31],
            after_seq: 0,
            limit: 1,
        }),
    );
    assert_eq!(mailbox_status(&invalid), Status::Invalid);
}

fn group_page(service: &Service) -> Vec<dyapp_client::Envelope> {
    let response = mailbox(
        service,
        &mut None,
        mailbox_request::Request::GroupFetch(proto::GroupFetch {
            topic: vec![9; 32],
            after_seq: 0,
            limit: 10,
        }),
    );
    assert_eq!(mailbox_status(&response), Status::Ok);
    response
        .envelopes
        .into_iter()
        .map(|record| {
            let envelope = proto::Envelope::decode(record.payload.as_slice()).unwrap();
            dyapp_client::Envelope {
                id: envelope.id,
                sender_key: record.public_key,
                ciphertext: envelope.ciphertext,
            }
        })
        .collect()
}

#[test]
fn replicated_group_envelopes_deduplicate_across_two_nodes() {
    let (_first_dir, first) = service_with(|_| {});
    let (_second_dir, second) = service_with(|_| {});
    let sender = Identity::try_generate().unwrap();
    let envelope = proto::Envelope {
        id: vec![1; 16],
        mailbox: vec![9; 32],
        ciphertext: vec![7],
        ..Default::default()
    };
    let signed = sender.sign(Domain::Envelope, envelope.encode_to_vec());
    let put = mailbox(
        &first,
        &mut None,
        mailbox_request::Request::Put(signed.clone()),
    );
    assert_eq!(mailbox_status(&put), Status::Ok);
    let replicated = mailbox(
        &second,
        &mut None,
        mailbox_request::Request::ReplicaPut(proto::Envelopes {
            envelopes: vec![signed],
            ..Default::default()
        }),
    );
    assert_eq!(mailbox_status(&replicated), Status::Ok);
    let merged = dyapp_client::dedup_group_envelopes(
        [group_page(&first), group_page(&second)]
            .into_iter()
            .flatten(),
    );
    assert_eq!(merged.len(), 1);
}

#[test]
fn fetch_cursor_advances_and_rejects_malformed_position() {
    let (_service_test_dir, service) = service_with(|_| {});
    let sender = Identity::try_generate().unwrap();
    let device = Identity::try_generate().unwrap();
    let address = dyapp_identity::key_hash(&device.public_key()).to_vec();
    for n in [1u8, 2] {
        let envelope = proto::Envelope {
            id: vec![n; 16],
            mailbox: address.clone(),
            ciphertext: vec![n],
            ..Default::default()
        };
        let signed = sender.sign(Domain::Envelope, envelope.encode_to_vec());
        let response = mailbox(&service, &mut None, mailbox_request::Request::Put(signed));
        assert_eq!(mailbox_status(&response), Status::Ok);
    }
    let mut nonce = None;
    let read = |service: &Service, nonce: &mut Option<[u8; 32]>, cursor| {
        fetch_from(service, &device, nonce, cursor)
    };
    let first = read(&service, &mut nonce, Vec::new());
    assert_eq!(mailbox_status(&first), Status::Ok);
    assert_eq!(first.envelopes.len(), 1);
    assert!(first.more);
    assert_eq!(first.next_cursor.len(), 10);
    let second = read(&service, &mut nonce, first.next_cursor);
    assert_eq!(mailbox_status(&second), Status::Ok);
    assert_eq!(second.envelopes.len(), 1);
    assert!(!second.more);
    assert_ne!(first.envelopes, second.envelopes);
    for invalid in [
        vec![1, 0],
        vec![1, 2, 0, 0, 0, 0, 0, 0, 0, 1],
        vec![1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ] {
        assert_eq!(
            mailbox_status(&read(&service, &mut nonce, invalid)),
            Status::Invalid
        );
    }
}

#[test]
fn put_group_binds_the_mailbox_and_source_group() {
    let (_service_test_dir, service) = service();
    let sender = Identity::try_generate().unwrap();
    let envelope = proto::Envelope {
        id: vec![1; 16],
        mailbox: vec![7; 32],
        ciphertext: vec![1],
        ..Default::default()
    };
    let record = sender.sign(Domain::Envelope, envelope.encode_to_vec());
    let first = service.put_group(&record, &peer("source-a"));
    assert_eq!(first.len(), 8);
    let other = Peer {
        group: "other".into(),
        ..peer("source-b")
    };
    assert_ne!(service.put_group(&record, &other), first);
    let malformed = SignedRecord {
        payload: vec![0xff],
        ..Default::default()
    };
    assert_eq!(
        service.put_group(&malformed, &peer("bad")),
        Vec::<u8>::new()
    );
}

#[test]
fn deny_list_refuses_without_strikes() {
    let (_service_test_dir, mut service) = service_with(|l| l.strikes_to_ban = 1);
    let (listed, device) = (
        Identity::try_generate().unwrap(),
        Identity::try_generate().unwrap(),
    );
    let address = dyapp_identity::key_hash(&device.public_key()).to_vec();
    let listed_id = dyapp_identity::key_hash(&listed.public_key()).to_vec();
    *service.deny.get_mut().unwrap() =
        [hex(&listed_id), hex(&address), "bad".into(), "g6".into()].into();
    let profile = |p: &str, request| status(&service.profile(&peer(p), request).unwrap());
    let record = Profile::default().sign(&listed);
    assert_eq!(profile("p", publish(record)), Status::Refused);
    assert_eq!(profile("p", get(listed_id)), Status::Refused);
    assert_eq!(profile("bad", get(vec![1; 32])), Status::Refused);
    let group = Peer {
        id: "q".into(),
        group: "g6".into(),
        coarse: "g6".into(),
    };
    let response = service.profile(&group, get(vec![1; 32])).unwrap();
    assert_eq!(status(&response), Status::Refused);
    let envelope = proto::Envelope {
        id: vec![1; 16],
        mailbox: address,
        ciphertext: vec![1],
        ..Default::default()
    };
    let to_listed = Identity::try_generate()
        .unwrap()
        .sign(Domain::Envelope, envelope.encode_to_vec());
    let put = mailbox_request::Request::Put(to_listed);
    assert_eq!(
        mailbox_status(&mailbox(&service, &mut None, put)),
        Status::Refused
    );
    assert!(!service.reputation.banned("p"));
    assert_eq!(profile("p", get(vec![1; 32])), Status::NotFound);
}

fn client_inventory_is_denied(service: &Service, address: &[u8]) {
    let client = service
        .mailbox(
            &peer("p"),
            &mut None,
            MailboxRequest {
                request: Some(mailbox_request::Request::Inventory(proto::Inventory {
                    mailbox: address.to_vec(),
                    ids: vec![vec![9; 16]],
                })),
            },
        )
        .unwrap();
    assert_eq!(mailbox_status(&client), Status::Denied);
    assert_eq!(client.missing.len(), 0);
    assert!(service.reputation.banned("p"));
}

fn replica_inventory(service: &Service, address: &[u8], ids: Vec<Vec<u8>>) -> MailboxResponse {
    let request = mailbox_request::Request::Inventory(proto::Inventory {
        mailbox: address.to_vec(),
        ids,
    });
    mailbox(service, &mut None, request)
}

#[test]
fn inventory_names_gaps_and_replica_put_fills_them() {
    let (_service_test_dir, service) = service_with(|l| l.strikes_to_ban = 1);
    let sender = Identity::try_generate().unwrap();
    let address = vec![7; 32];
    let signed = |id: u8| {
        let envelope = proto::Envelope {
            id: vec![id; 16],
            mailbox: address.clone(),
            ciphertext: vec![id],
            ..Default::default()
        };
        sender.sign(Domain::Envelope, envelope.encode_to_vec())
    };
    let put = mailbox_request::Request::Put(signed(1));
    assert_eq!(
        mailbox_status(&mailbox(&service, &mut None, put)),
        Status::Ok
    );
    let inventory = |ids| replica_inventory(&service, &address, ids);
    let response = inventory(vec![vec![1; 16], vec![2; 16]]);
    assert_eq!(response.missing, [vec![2; 16]]);
    assert_eq!(
        mailbox_status(&inventory(vec![vec![2; 3]])),
        Status::Invalid
    );
    let ids: Vec<_> = (0..MAX_INVENTORY)
        .map(|i| u32::try_from(i).unwrap().to_be_bytes().repeat(4))
        .collect();
    assert_eq!(mailbox_status(&inventory(ids.clone())), Status::Ok);
    let mut too_many = ids;
    too_many.push(vec![9; 16]);
    assert_eq!(mailbox_status(&inventory(too_many)), Status::Invalid);
    let batch = |envelopes| {
        let request = mailbox_request::Request::ReplicaPut(proto::Envelopes {
            envelopes,
            ..Default::default()
        });
        mailbox_status(&mailbox(&service, &mut None, request))
    };
    assert_eq!(batch(vec![signed(2)]), Status::Ok);
    assert_eq!(inventory(vec![vec![2; 16]]).missing.len(), 0);
    let mut forged = signed(3);
    forged.signature[0] ^= 1;
    assert_eq!(batch(vec![signed(4), forged]), Status::Denied);
    assert_eq!(service.held(&address).unwrap().len(), 3);
    assert_eq!(service.held_ids(&address).unwrap().len(), 3);
    // A client asking for an inventory is refused before any read, with a strike.
    client_inventory_is_denied(&service, &address);
}

#[test]
fn mailbox_size_hints_cover_boundaries_local_replicas_and_denied_batch_priority() {
    let (_s_test_dir, s) = service();
    let owner = Identity::try_generate().unwrap();
    let mut envelope = proto::Envelope {
        id: vec![4; 16],
        mailbox: vec![7; 32],
        ciphertext: vec![0; MAX_ENVELOPE_BYTES],
        ..Default::default()
    };
    let overhead = envelope.encoded_len() - envelope.ciphertext.len();
    envelope.ciphertext.resize(MAX_ENVELOPE_BYTES - overhead, 0);
    let payload = envelope.encode_to_vec();
    assert_eq!(payload.len(), MAX_ENVELOPE_BYTES);
    let exact = owner.sign(Domain::Envelope, payload);
    let response = s
        .put(
            &exact,
            false,
            mailbox_role::Source::Local,
            MAX_ENVELOPE_BYTES - 1,
            "local",
            mailbox_role::Group::Label(&[]),
        )
        .unwrap();
    assert_eq!(
        (response.status, response.max_bytes),
        (i32::from(Status::TooLarge), (MAX_ENVELOPE_BYTES - 1) as u64)
    );
    let response = s
        .mailbox(
            &peer("limits"),
            &mut None,
            MailboxRequest {
                request: Some(mailbox_request::Request::Put(exact.clone())),
            },
        )
        .unwrap();
    assert_eq!(
        (response.status, response.max_bytes),
        (i32::from(Status::Ok), 0)
    );
    let response = s.store_mailbox(&exact, "local", &[]).unwrap();
    assert_eq!(
        (response.status, response.max_bytes),
        (i32::from(Status::Ok), 0)
    );
    check_oversized_mailbox_hints(&s, &mut envelope, &owner, exact);
}

fn check_oversized_mailbox_hints(
    s: &Service,
    envelope: &mut proto::Envelope,
    owner: &Identity,
    exact: SignedRecord,
) {
    envelope.ciphertext.push(0);
    let large = owner.sign(Domain::Envelope, envelope.encode_to_vec());
    assert_eq!(large.payload.len(), MAX_ENVELOPE_BYTES + 1);
    let response = s
        .mailbox(
            &peer("limits"),
            &mut None,
            MailboxRequest {
                request: Some(mailbox_request::Request::Put(large.clone())),
            },
        )
        .unwrap();
    assert_eq!(
        (response.status, response.max_bytes),
        (i32::from(Status::TooLarge), MAX_ENVELOPE_BYTES as u64)
    );
    let response = s.store_mailbox(&large, "local", &[]).unwrap();
    assert_eq!(
        (response.status, response.max_bytes),
        (i32::from(Status::TooLarge), ENVELOPE_ACCEPT_BYTES as u64)
    );
    check_replica_mailbox_hints(s, large, exact);
}

fn check_replica_mailbox_hints(s: &Service, large: SignedRecord, exact: SignedRecord) {
    let from = replica_peer("limit-node");
    let response = s
        .mailbox(
            &from,
            &mut None,
            MailboxRequest {
                request: Some(mailbox_request::Request::ReplicaPut(proto::Envelopes {
                    envelopes: vec![large.clone(), exact.clone()],
                    ..Default::default()
                })),
            },
        )
        .unwrap();
    assert_eq!(
        (response.status, response.max_bytes),
        (i32::from(Status::TooLarge), ENVELOPE_ACCEPT_BYTES as u64)
    );
    let mut forged = exact;
    forged.signature[0] ^= 1;
    for envelopes in [vec![large.clone(), forged.clone()], vec![forged, large]] {
        let response = s
            .mailbox(
                &from,
                &mut None,
                MailboxRequest {
                    request: Some(mailbox_request::Request::ReplicaPut(proto::Envelopes {
                        envelopes,
                        ..Default::default()
                    })),
                },
            )
            .unwrap();
        assert_eq!(
            (response.status, response.max_bytes),
            (i32::from(Status::Denied), 0)
        );
    }
}

#[test]
fn mailbox_put_fetch_ack_forged_and_replayed() {
    let (_service_test_dir, service) = service();
    let (device, sender, thief) = (
        Identity::try_generate().unwrap(),
        Identity::try_generate().unwrap(),
        Identity::try_generate().unwrap(),
    );
    let address = dyapp_identity::key_hash(&device.public_key()).to_vec();
    let (mut conn, mut other) = (None, None);

    let signed = check_invalid_puts(&service, &sender, &address, &mut conn);
    check_fetch_replays(&service, &device, &mut conn, &mut other, signed);
    check_ack_replays(&service, &device, &thief, &mut conn);
    check_replica_acks(&service, &device, &sender, &thief, &address, &mut conn);
}

fn signed_test_envelope(
    sender: &Identity,
    address: &[u8],
    id: Vec<u8>,
    ciphertext: Vec<u8>,
) -> SignedRecord {
    let envelope = proto::Envelope {
        id,
        mailbox: address.to_vec(),
        ciphertext,
        ..Default::default()
    };
    sender.sign(Domain::Envelope, envelope.encode_to_vec())
}

fn check_invalid_puts(
    service: &Service,
    sender: &Identity,
    address: &[u8],
    conn: &mut Option<[u8; 32]>,
) -> SignedRecord {
    let signed = signed_test_envelope(sender, address, vec![7; 16], vec![1]);
    let response = mailbox(service, conn, mailbox_request::Request::Put(signed.clone()));
    assert_eq!(mailbox_status(&response), Status::Ok);
    let mut forged = signed.clone();
    forged.payload.push(0);
    let response = mailbox(service, conn, mailbox_request::Request::Put(forged));
    assert_eq!(mailbox_status(&response), Status::Denied);
    let wrong_domain = sender.sign(Domain::Profile, signed.payload.clone());
    let response = mailbox(service, conn, mailbox_request::Request::Put(wrong_domain));
    assert_eq!(mailbox_status(&response), Status::Denied);
    let malformed = signed_test_envelope(sender, address, vec![7; 5], vec![1]);
    let response = mailbox(service, conn, mailbox_request::Request::Put(malformed));
    assert_eq!(mailbox_status(&response), Status::Invalid);
    let large = signed_test_envelope(sender, address, vec![8; 16], vec![0; MAX_ENVELOPE_BYTES]);
    let response = mailbox(service, conn, mailbox_request::Request::Put(large));
    assert_eq!(mailbox_status(&response), Status::TooLarge);
    signed
}

fn check_fetch_replays(
    service: &Service,
    device: &Identity,
    conn: &mut Option<[u8; 32]>,
    other: &mut Option<[u8; 32]>,
    signed: SignedRecord,
) {
    // No challenge yet, then a nonce issued on another connection.
    let response = mailbox(service, conn, fetch(device, vec![0; 32]));
    assert_eq!(mailbox_status(&response), Status::Denied);
    let foreign = challenge(service, other);
    let response = mailbox(service, conn, fetch(device, foreign));
    assert_eq!(mailbox_status(&response), Status::Denied);

    // A fetch signed as an ack, then the real fetch and its replay.
    let nonce = challenge(service, conn);
    let ack_signed = proto::Fetch {
        nonce: nonce.clone(),
        ..proto::Fetch::default()
    };
    let cross = device.sign(Domain::MailboxAck, ack_signed.encode_to_vec());
    let response = mailbox(service, conn, mailbox_request::Request::Fetch(cross));
    assert_eq!(mailbox_status(&response), Status::Denied);
    let nonce = challenge(service, conn);
    let request = fetch(device, nonce);
    let response = mailbox(service, conn, request.clone());
    assert_eq!(
        (mailbox_status(&response), response.envelopes, response.more),
        (Status::Ok, vec![signed], false)
    );
    assert_eq!(
        mailbox_status(&mailbox(service, conn, request)),
        Status::Denied
    );
}

fn check_ack_replays(
    service: &Service,
    device: &Identity,
    thief: &Identity,
    conn: &mut Option<[u8; 32]>,
) {
    // Another key reads and acks only its own, empty mailbox.
    let nonce = challenge(service, conn);
    let response = mailbox(service, conn, fetch(thief, nonce));
    assert_eq!(
        (mailbox_status(&response), response.envelopes.len()),
        (Status::Ok, 0)
    );
    let ack = |key: &Identity, nonce| {
        let ack = proto::Ack {
            nonce,
            ids: vec![vec![7; 16]],
        };
        mailbox_request::Request::Ack(key.sign(Domain::MailboxAck, ack.encode_to_vec()))
    };
    let nonce = challenge(service, conn);
    assert_eq!(
        mailbox_status(&mailbox(service, conn, ack(thief, nonce))),
        Status::Ok
    );
    let nonce = challenge(service, conn);
    assert_eq!(
        mailbox(service, conn, fetch(device, nonce)).envelopes.len(),
        1
    );

    let nonce = challenge(service, conn);
    let request = ack(device, nonce);
    assert_eq!(
        mailbox_status(&mailbox(service, conn, request.clone())),
        Status::Ok
    );
    assert_eq!(
        mailbox_status(&mailbox(service, conn, request)),
        Status::Denied
    );
    let nonce = challenge(service, conn);
    let checked_items = mailbox(service, conn, fetch(device, nonce)).envelopes;
    assert_eq!(checked_items.len(), 0);
}

fn check_replica_acks(
    service: &Service,
    device: &Identity,
    sender: &Identity,
    thief: &Identity,
    address: &[u8],
    conn: &mut Option<[u8; 32]>,
) {
    // An ack forwarded by another replica needs no nonce of this connection, only the key.
    let signed = signed_test_envelope(sender, address, vec![7; 16], vec![2]);
    let response = mailbox(service, conn, mailbox_request::Request::Put(signed));
    assert_eq!(mailbox_status(&response), Status::Ok);
    let replica = |key: &Identity| {
        let ack = proto::Ack {
            nonce: vec![0; 32],
            ids: vec![vec![7; 16]],
        };
        mailbox_request::Request::ReplicaAck(key.sign(Domain::MailboxAck, ack.encode_to_vec()))
    };
    assert_eq!(
        mailbox_status(&mailbox(service, conn, replica(thief))),
        Status::Ok
    );
    let nonce = challenge(service, conn);
    let left = mailbox(service, conn, fetch(device, nonce));
    assert_eq!(left.envelopes.len(), 1);
    assert_eq!(
        mailbox_status(&mailbox(service, conn, replica(device))),
        Status::Ok
    );
    let nonce = challenge(service, conn);
    let checked_items = mailbox(service, conn, fetch(device, nonce)).envelopes;
    assert_eq!(checked_items.len(), 0);
}

#[test]
fn full_stores_and_byte_rate_refuse_requests() {
    let identity = Identity::try_generate().unwrap();
    let profile = || {
        publish(
            Profile {
                version: 1,
                ..Profile::default()
            }
            .sign(&identity),
        )
    };
    let envelope = proto::Envelope {
        id: vec![7; 16],
        mailbox: vec![1; 32],
        ciphertext: vec![1],
        ..Default::default()
    };
    let put =
        mailbox_request::Request::Put(identity.sign(Domain::Envelope, envelope.encode_to_vec()));

    let (_service_test_dir, service) =
        service_with(|l| (l.profiles_max_mb, l.messages_max_mb) = (0, 0));
    assert_eq!(
        status(&service.profile(&peer("p"), profile()).unwrap()),
        Status::Full
    );
    let response = mailbox(&service, &mut None, put.clone());
    assert_eq!(mailbox_status(&response), Status::Full);
    let (_service_test_dir, service) = service_with(|l| l.min_free_mb = u64::MAX);
    assert_eq!(
        status(&service.profile(&peer("p"), profile()).unwrap()),
        Status::Full
    );

    check_byte_rate_and_memory_refusals(put);
}

fn check_byte_rate_and_memory_refusals(put: mailbox_request::Request) {
    // The byte rate sheds profiles before the mailbox within a second.
    let (_service_test_dir, service) = service_with(|l| l.bytes_per_second = 1 << 30);
    service.traffic.add((1 << 30) / 100 * 92);
    let limited = status(&service.profile(&peer("p"), get(vec![0; 32])).unwrap());
    assert_eq!(limited, Status::RateLimited);
    let response = mailbox(&service, &mut None, put.clone());
    assert_eq!(
        mailbox_status(&response),
        Status::Ok,
        "mailbox shed before the limit"
    );
    service.traffic.add(1 << 30);
    let response = mailbox(&service, &mut None, put.clone());
    assert_eq!(mailbox_status(&response), Status::RateLimited);
    assert_eq!(service.refused[5].load(Ordering::Relaxed), 2);
    service.report();

    // Memory: refused from 80 % of max_memory_mb, without a strike; dropped from 100 %.
    let (_service_test_dir, service) = service_with(|l| l.strikes_to_ban = 1);
    service.memory.set(85);
    let response = mailbox(&service, &mut None, put.clone());
    assert_eq!(mailbox_status(&response), Status::RateLimited);
    assert!(!service.overloaded() && !service.reputation.banned("p"));
    service.memory.set(100);
    assert!(service.overloaded());
    service.memory.set(10);
    assert!(!service.overloaded());
    let response = mailbox(&service, &mut None, put);
    assert_eq!(mailbox_status(&response), Status::Ok);
}

#[test]
fn group_and_sender_quotas_and_bans() {
    let clock = crate::clock::Manual::new();
    let (_service_test_dir, service) = service_with_clock(
        |l| {
            (l.ip_group_requests_per_second, l.strikes_to_ban) = (2, 2);
            l.sender_puts_per_second = 1;
        },
        clock.clock(),
    );
    let id = || get(vec![0; 32]);
    // Two peer IDs in one IP group share its quota; another group is unaffected.
    assert_eq!(
        status(&service.profile(&peer("a"), id()).unwrap()),
        Status::NotFound
    );
    assert_eq!(
        status(&service.profile(&peer("b"), id()).unwrap()),
        Status::NotFound
    );
    let limited = service.profile(&peer("c"), id()).unwrap();
    assert_eq!(status(&limited), Status::RateLimited);
    let other = Peer {
        id: "d".into(),
        group: "h".into(),
        coarse: "h".into(),
    };
    assert_eq!(
        status(&service.profile(&other, id()).unwrap()),
        Status::NotFound
    );

    check_sender_quotas_and_bans();
}

fn check_sender_quotas_and_bans() {
    let sender = Identity::from_secret(&[1; 32]);
    let independent = Identity::from_secret(&[2; 32]);
    let clock = crate::clock::Manual::new();
    let (_service_test_dir, service) = service_with_clock(
        |l| {
            l.sender_puts_per_second = 1;
            l.strikes_to_ban = 2;
        },
        clock.clock(),
    );
    let put = |peer: &Peer, signer: &Identity, id: u8| {
        let envelope = proto::Envelope {
            id: vec![id; 16],
            mailbox: vec![1; 32],
            ciphertext: vec![1],
            ..Default::default()
        };
        let request = MailboxRequest {
            request: Some(mailbox_request::Request::Put(
                signer.sign(Domain::Envelope, envelope.encode_to_vec()),
            )),
        };
        mailbox_status(&service.mailbox(peer, &mut None, request).unwrap())
    };
    let first = peer("e");
    let second = Peer {
        id: "second-device".into(),
        group: "i".into(),
        coarse: "i".into(),
    };
    assert_eq!(put(&first, &sender, 1), Status::Ok);
    assert_eq!(put(&second, &sender, 2), Status::RateLimited);
    assert_eq!(put(&second, &independent, 3), Status::Ok);
    clock.advance(std::time::Duration::from_secs(1));
    assert_eq!(put(&second, &sender, 2), Status::Ok);

    // A second forged record bans the peer: even a valid request is refused.
    let mut forged = Profile::default().sign(&sender);
    forged.payload.push(0);
    let bad = |group: &str| Peer {
        id: "f".into(),
        group: group.into(),
        coarse: group.into(),
    };
    for group in ["j", "k"] {
        let response = service.profile(&bad(group), publish(forged.clone()));
        assert_eq!(status(&response.unwrap()), Status::Denied);
    }
    assert!(service.reputation.banned("f"));
    let refused = service.profile(&bad("l"), get(vec![0; 32])).unwrap();
    assert_eq!(status(&refused), Status::RateLimited);
}

#[test]
fn rate_limit_and_info() {
    let (_service_test_dir, mut service) = service();
    service.rate_limiter = PeerRateLimiter::new(1);
    let id = vec![0; 32];
    assert_eq!(
        status(&service.profile(&peer("p"), get(id.clone())).unwrap()),
        Status::NotFound
    );
    assert_eq!(
        status(&service.profile(&peer("p"), get(id.clone())).unwrap()),
        Status::RateLimited
    );
    assert_eq!(
        status(&service.profile(&peer("q"), get(id)).unwrap()),
        Status::NotFound
    );

    let info = service.node(
        &peer("q"),
        NodeRequest {
            request: Some(node_request::Request::Info(proto::InfoRequest {})),
        },
    );
    assert_eq!(
        info.info.unwrap().roles,
        vec![i32::from(proto::Role::Store)]
    );
    check_deny_and_turn(&mut service);
}

fn check_deny_and_turn(service: &mut Service) {
    let deny_list = || NodeRequest {
        request: Some(node_request::Request::DenyList(proto::DenyListRequest {})),
    };
    let not_shared = service.node(&peer("r"), deny_list());
    assert_eq!(not_shared.status, i32::from(Status::NotFound));
    *service.shared_deny.get_mut().unwrap() = Some(SignedRecord::default());
    assert!(service.node(&peer("s"), deny_list()).deny_list.is_some());
    *service.deny.get_mut().unwrap() = ["d".into()].into();
    let info = NodeRequest {
        request: Some(node_request::Request::Info(proto::InfoRequest {})),
    };
    for request in [info, deny_list()] {
        let refused = service.node(&peer("d"), request);
        assert_eq!(refused.status, i32::from(Status::Refused));
        assert!(refused.info.is_none() && refused.deny_list.is_none());
    }
    service.deny.get_mut().unwrap().clear();
    let turn = NodeRequest {
        request: Some(node_request::Request::Turn(proto::TurnRequest {})),
    };
    let unsupported = service.node(&peer("q"), turn);
    assert_eq!(unsupported.status, i32::from(Status::Unsupported));
    service.config.roles.push(Role::Turn);
    service.config.turn.secret = "secret".into();
    let credentials = service.node(&peer("t"), turn).turn.unwrap();
    // The user is a pseudonym of the IP group, not the peer ID.
    let user = credentials.username.split_once(':').unwrap().1.to_owned();
    assert_eq!(user.len(), 16);
    let again = service.node(&peer("u"), turn).turn.unwrap();
    assert!(again.username.ends_with(&format!(":{user}")));
    let other = Peer {
        group: "h".into(),
        ..peer("v")
    };
    let other = service.node(&other, turn).turn.unwrap();
    assert!(!other.username.ends_with(&format!(":{user}")));
    // Vector from Python: base64(hmac.new(b"secret", user, sha1).digest()).
    let known = turn_credentials(&service.config.turn, "12D3KooWpeer", 1_000_000).unwrap();
    assert_eq!(known.username, "1003600:12D3KooWpeer");
    assert_eq!(known.password, "33Vkitp/KSZTCIYERO5wm1HgMoc="); // gitleaks:allow (test vector)
}

fn exact_signal(sender: &Identity, address: &[u8]) -> SignedRecord {
    let mut exact = proto::Envelope {
        id: vec![5; 16],
        mailbox: address.to_vec(),
        ciphertext: vec![0; MAX_SIGNAL_BYTES],
        class: proto::EnvelopeClass::Signal.into(),
        ..Default::default()
    };
    let overhead = exact.encoded_len() - exact.ciphertext.len();
    exact.ciphertext.resize(MAX_SIGNAL_BYTES - overhead, 0);
    assert_eq!(exact.encode_to_vec().len(), MAX_SIGNAL_BYTES);
    sender.sign(Domain::Envelope, exact.encode_to_vec())
}

#[test]
fn signals_are_small_counted_apart_and_evict_the_oldest() {
    use proto::EnvelopeClass::{Message, Signal};
    let (_service_test_dir, service) = service_with(|l| {
        l.signal_max_kb = 2;
        l.sender_puts_per_second = 1000;
    });
    let (device, sender) = (
        Identity::try_generate().unwrap(),
        Identity::try_generate().unwrap(),
    );
    let address = dyapp_identity::key_hash(&device.public_key()).to_vec();
    let record = |id: u8, class: proto::EnvelopeClass, len| {
        let envelope = proto::Envelope {
            id: vec![id; 16],
            mailbox: address.clone(),
            ciphertext: vec![id; len],
            class: class.into(),
            ..Default::default()
        };
        sender.sign(Domain::Envelope, envelope.encode_to_vec())
    };
    let mut conn = None;
    let large = mailbox_request::Request::Put(record(9, Signal, MAX_SIGNAL_BYTES));
    let response = mailbox(&service, &mut conn, large);
    assert_eq!(
        (mailbox_status(&response), response.max_bytes),
        (Status::TooLarge, MAX_SIGNAL_BYTES as u64)
    );
    let exact = exact_signal(&sender, &address);
    let response = mailbox(&service, &mut conn, mailbox_request::Request::Put(exact));
    assert_eq!(mailbox_status(&response), Status::Ok);
    // Later signals overflow the 2 KiB quota and evict the oldest; the message still fits.
    let records = [
        record(1, Signal, 600),
        record(2, Signal, 600),
        record(3, Signal, 600),
        record(4, Message, 600),
    ];
    for put in &records {
        let put = mailbox_request::Request::Put(put.clone());
        let response = mailbox(&service, &mut conn, put);
        assert_eq!(mailbox_status(&response), Status::Ok);
    }
    let nonce = challenge(&service, &mut conn);
    let response = mailbox(&service, &mut conn, fetch(&device, nonce));
    let [_, second, third, message] = records;
    assert_eq!(response.envelopes, vec![message, second, third]);
}

#[test]
fn info_reports_signal_limits_only_with_the_store_role() {
    let (_service_test_dir, mut service) = service_with(|l| {
        l.signal_max_kb = 3;
        l.mailbox_pool_kb = 200;
        l.require_write_tokens = true;
    });
    service.config.roles = vec![Role::Store];
    let info = service.info();
    assert_eq!(
        (
            info.max_signal_bytes,
            info.signal_quota_bytes,
            info.mailbox_pool_bytes,
            info.require_write_tokens
        ),
        (MAX_SIGNAL_BYTES as u64, 3 * 1024, 200 * 1024, true)
    );
    service.config.roles.clear();
    let info = service.info();
    assert_eq!(
        (
            info.max_signal_bytes,
            info.signal_quota_bytes,
            info.mailbox_pool_bytes,
            info.require_write_tokens
        ),
        (0, 0, 0, false)
    );
}
