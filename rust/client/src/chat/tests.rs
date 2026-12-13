use super::{
    apply_all, message, pad, remove, unpad, AttachmentMessage, AttachmentWire, Body, Delivery,
    Event, PeerChange, Receipt, TokenAnswer, TokenAsk, TokenRequest, MAX_NOTE_CHARS,
    MAX_RECEIPT_IDS, MAX_TEXT_BYTES, MAX_TOKENS, MIN_PADDED_BYTES,
};
use crate::attachment::{MAX_MIME_BYTES, MAX_PREVIEW_BYTES};
use crate::interactions::{Interaction, Kind};
use crate::Envelope;
use dyapp_identity::{Domain, Identity};
use dyapp_messaging::mls::{Device, Group};
use dyapp_p2p_net::proto;
use dyapp_profile::{Profile, VerifiedProfile};
use prost::Message as _;

fn person() -> (Identity, Device, VerifiedProfile) {
    let identity = Identity::try_generate().unwrap();
    let device = Device::new(&identity, Identity::try_generate().unwrap().public_key(), 1).unwrap();
    let profile = Profile {
        version: 1,
        devices: vec![device.certificate().clone()],
        ..Default::default()
    }
    .sign(&identity);
    (identity, device, dyapp_profile::verify(&profile).unwrap())
}

fn envelope(id: u8, ciphertext: Vec<u8>) -> Envelope {
    Envelope {
        id: vec![id],
        sender_key: Vec::new(),
        ciphertext,
    }
}

#[test]
fn removing_a_dropped_device_commits_to_those_that_stay() {
    let (_, alice, alice_profile) = person();
    let (bob_identity, bob, bob_profile) = person();
    let (_, carol, carol_profile) = person();
    let mut profiles = [alice_profile, bob_profile, carol_profile];
    let packages = [
        bob.key_package(false).unwrap(),
        carol.key_package(false).unwrap(),
    ];
    let (mut group, _) = alice.create_group(&packages, &profiles).unwrap();
    assert_eq!(
        remove(&mut group, &alice, &profiles).unwrap(),
        [] as [crate::chat::Delivery; 0]
    );
    let dropped = Profile {
        version: 2,
        ..Default::default()
    };
    profiles[1] = dyapp_profile::verify(&dropped.sign(&bob_identity)).unwrap();
    let deliveries = remove(&mut group, &alice, &profiles).unwrap();
    assert_eq!(deliveries.len(), 1);
    let carol_key = carol.device_key().unwrap().try_into().unwrap();
    assert_eq!(deliveries[0].mailbox, crate::mailbox(&carol_key));
}

#[test]
fn applies_a_welcome_then_a_message_and_acks_both() {
    let (alice_identity, alice, alice_profile) = person();
    let (_, bob, bob_profile) = person();
    let profiles = [alice_profile, bob_profile];
    let package = bob.key_package(false).unwrap();
    let (mut group, welcome) = alice.create_group(&[package], &profiles).unwrap();
    let mut groups = Vec::new();
    let (events, acked) = apply_all(&bob, &mut groups, vec![envelope(1, welcome)], &profiles);
    assert_eq!(events, [Event::Joined(group.id().to_vec())]);
    assert_eq!(acked, [vec![1]]);
    let timed = Body::Text {
        id: [1; 16],
        hlc: Some(123 << 16),
        text: b"hi".to_vec(),
    };
    let sent = message(&mut group, &alice, &timed).unwrap();
    let (events, acked) = apply_all(
        &bob,
        &mut groups,
        vec![envelope(2, sent[0].mls.clone())],
        &profiles,
    );
    let expected = [Event::Message {
        group: group.id().to_vec(),
        sender: alice_identity.peer_id(),
        device: alice.device_key().unwrap(),
        body: timed,
    }];
    assert_eq!(events, expected);
    assert_eq!(acked, [vec![2]]);

    assert_forward(
        &mut group,
        &alice_identity,
        &alice,
        &bob,
        &mut groups,
        &profiles,
    );
    assert_interaction(&mut group, &alice, &bob, &mut groups, &profiles);
    assert_signals(&mut group, &alice, &bob, &mut groups, &profiles);

    // An untagged plaintext, as before the frame, is refused and still acked.
    let raw = group.encrypt(&alice, &pad(b"hi")).unwrap();
    let (events, acked) = apply_all(&bob, &mut groups, vec![envelope(4, raw)], &profiles);
    assert_eq!(
        events,
        [Event::Refused("bad reply: unknown message kind".into())]
    );
    assert_eq!(acked, [vec![4]]);
}

fn assert_forward(
    group: &mut Group,
    alice_identity: &Identity,
    alice: &Device,
    bob: &Device,
    groups: &mut Vec<Group>,
    profiles: &[VerifiedProfile],
) {
    // A forward arrives marked as forwarded, from the forwarder.
    let forward = Body::Forwarded(Box::new(Body::text_with_id(
        [1; 16],
        b"carol's words".to_vec(),
    )));
    let sent = message(group, alice, &forward).unwrap();
    let (events, _) = apply_all(
        bob,
        groups,
        vec![envelope(9, sent[0].mls.clone())],
        profiles,
    );
    let expected = [Event::Message {
        group: group.id().to_vec(),
        sender: alice_identity.peer_id(),
        device: alice.device_key().unwrap(),
        body: forward,
    }];
    assert_eq!(events, expected);
}

fn assert_interaction(
    group: &mut Group,
    alice: &Device,
    bob: &Device,
    groups: &mut Vec<Group>,
    profiles: &[VerifiedProfile],
) {
    let like = Interaction {
        kind: Kind::Like,
        event_id: [7; 16],
        hlc: 42,
    };
    let sent = message(group, alice, &Body::Interaction(like)).unwrap();
    // Padded from 256 bytes, not 1 KiB.
    assert!(
        sent[0].mls.len() < MIN_PADDED_BYTES,
        "{}",
        sent[0].mls.len()
    );
    let (events, acked) = apply_all(
        bob,
        groups,
        vec![envelope(3, sent[0].mls.clone())],
        profiles,
    );
    let [Event::Interaction { device, event, .. }] = events.as_slice() else {
        panic!("expected decrypted interaction");
    };
    assert_eq!(*event, like);
    assert_eq!(*device, alice.device_key().unwrap());
    assert_eq!(acked, [vec![3]]);
}

fn assert_signals(
    group: &mut Group,
    alice: &Device,
    bob: &Device,
    groups: &mut Vec<Group>,
    profiles: &[VerifiedProfile],
) {
    // Presence and read receipts are signals too: short padding, delivered as message bodies.
    for (id, signal) in [
        (5, Body::Presence { hlc: 43 }),
        (6, Body::Read { up_to: [9; 16] }),
    ] {
        let sent = message(group, alice, &signal).unwrap();
        assert!(sent[0].mls.len() < MIN_PADDED_BYTES);
        let (events, _) = apply_all(
            bob,
            groups,
            vec![envelope(id, sent[0].mls.clone())],
            profiles,
        );
        let [Event::Message { body, .. }] = events.as_slice() else {
            panic!("expected a decrypted signal");
        };
        assert!(*body == signal);
    }
}

#[test]
fn body_frame_is_strict() {
    let like = Interaction {
        kind: Kind::Like,
        event_id: [7; 16],
        hlc: 42,
    };
    for body in [
        Body::text_with_id([1; 16], Vec::new()),
        Body::text_with_id([1; 16], b"hi".to_vec()),
        Body::Interaction(like),
        Body::Forwarded(Box::new(Body::text_with_id([1; 16], b"hi".to_vec()))),
    ] {
        assert!(Body::decode(&body.encode()).ok() == Some(body));
    }
    let tagged = Body::Interaction(like).encode();
    // Only a text or attachment is forwarded.
    let forwarded_like = [&[7], &tagged[..]].concat();
    for bad in [
        &b""[..],
        &[0],
        &[5],
        &[3],
        &[4],
        &[2, 1],
        &tagged[..tagged.len() - 1],
        &[7],
        &[7, 7, 1],
        &forwarded_like,
    ] {
        assert!(Body::decode(bad).is_err(), "{bad:?}");
    }
    // A text that starts like an interaction stays text.
    let text = [&[1u8][..], &[1; 16][..], &tagged[..]].concat();
    assert!(Body::decode(&text).ok() == Some(Body::text_with_id([1; 16], tagged)));
}

fn assert_invalid_message_operations() {
    let delete = Body::Delete {
        target: [1; 16],
        operation: [3; 16],
        hlc: 42,
    };
    for bad in [
        vec![1],
        vec![1; 16],
        Body::text_with_id([1; 16], vec![0; MAX_TEXT_BYTES + 1]).encode(),
        vec![8],
        vec![8; 40],
        Body::Edit {
            target: [1; 16],
            operation: [2; 16],
            hlc: 1,
            text: vec![0; MAX_TEXT_BYTES + 1],
        }
        .encode(),
        vec![9],
        vec![9; 40],
        [delete.encode(), vec![0]].concat(),
        [vec![7], delete.encode()].concat(),
        [
            vec![7],
            Body::Edit {
                target: [1; 16],
                operation: [2; 16],
                hlc: 1,
                text: vec![],
            }
            .encode(),
        ]
        .concat(),
        vec![10],
        vec![10; 8],
        vec![10; 10],
        vec![11],
        vec![11; 16],
        vec![11; 18],
        vec![12],
    ] {
        assert!(
            Body::decode(&bad).is_err(),
            "accepted bad body of {} bytes",
            bad.len()
        );
    }
}

#[test]
fn message_operations_have_strict_frames() {
    let edit = Body::Edit {
        target: [1; 16],
        operation: [2; 16],
        hlc: 0x0102_0304_0506_0708,
        text: b"new text".to_vec(),
    };
    let delete = Body::Delete {
        target: [1; 16],
        operation: [3; 16],
        hlc: 42,
    };
    let presence = Body::Presence {
        hlc: 0x0102_0304_0506_0708,
    };
    let read = Body::Read { up_to: [6; 16] };
    for body in [
        Body::text_with_id([4; 16], vec![5; MAX_TEXT_BYTES]),
        edit.clone(),
        delete.clone(),
        presence.clone(),
        read.clone(),
    ] {
        assert!(Body::decode(&body.encode()).ok() == Some(body));
    }
    assert_eq!(presence.encode(), [10, 1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(read.encode(), [&[11], &[6; 16][..]].concat());
    assert_eq!(
        &edit.encode()[33..41],
        &0x0102_0304_0506_0708u64.to_be_bytes()
    );
    assert_eq!(delete.encode().len(), 41);
    assert_invalid_message_operations();
}

#[test]
fn timed_text_is_strict_and_sendable() {
    let timed = Body::Text {
        id: [7; 16],
        hlc: Some(0x0102_0304_0506_0708),
        text: b"hello".to_vec(),
    };
    let encoded = timed.encode();
    assert_eq!(
        &encoded[..25],
        &[&[12][..], &[7; 16], &0x0102_0304_0506_0708u64.to_be_bytes()].concat()
    );
    assert!(Body::decode(&encoded).ok() == Some(timed.clone()));
    assert!(
        Body::decode(&[&[7][..], &encoded].concat()).ok()
            == Some(Body::Forwarded(Box::new(timed.clone())))
    );
    assert!(Body::decode(&encoded[..24]).is_err());
    assert!(Body::decode(
        &[
            vec![12],
            vec![7; 16],
            vec![0; 8],
            vec![0; MAX_TEXT_BYTES + 1]
        ]
        .concat()
    )
    .is_err());

    let (_, alice, alice_profile) = person();
    let (_, bob, bob_profile) = person();
    let (mut group, _) = alice
        .create_group(
            &[bob.key_package(false).unwrap()],
            &[alice_profile, bob_profile],
        )
        .unwrap();
    assert_eq!(message(&mut group, &alice, &timed).unwrap().len(), 1);
    assert_eq!(
        message(&mut group, &alice, &Body::Forwarded(Box::new(timed)))
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn token_bodies_are_strict() {
    let ask = TokenAsk {
        mailbox: vec![1; 32],
        epoch: 20_000,
        token_key: vec![2; 32],
    };
    let request = |asks: Vec<TokenAsk>| Body::TokenRequest(TokenRequest { asks });
    let answer = |signed_tokens: Vec<Vec<u8>>| Body::TokenAnswer(TokenAnswer { signed_tokens });
    for body in [
        request(vec![ask.clone()]),
        request(vec![ask.clone(); MAX_TOKENS]),
        answer(vec![vec![9; 200]]),
        answer(vec![vec![9]; MAX_TOKENS]),
    ] {
        assert!(Body::decode(&body.encode()).ok() == Some(body));
    }
    let short = |mailbox: usize, token_key: usize| TokenAsk {
        mailbox: vec![1; mailbox],
        token_key: vec![2; token_key],
        ..ask.clone()
    };
    for bad in [
        request(Vec::new()),
        request(vec![ask.clone(); MAX_TOKENS + 1]),
        request(vec![ask.clone(), short(31, 32)]),
        request(vec![short(32, 33)]),
        answer(Vec::new()),
        answer(vec![vec![9]; MAX_TOKENS + 1]),
        answer(vec![vec![9], Vec::new()]),
    ] {
        assert!(Body::decode(&bad.encode()).is_err());
    }
    assert!(Body::decode(&[3, 0xff]).is_err());
}

fn peer_change_body(peer: &str, change: PeerChange) -> Body {
    Body::PeerChange {
        peer: peer.to_owned(),
        hlc: 7,
        change,
    }
}

#[test]
fn peer_changes_are_strict() {
    let peer = "ab".repeat(32);
    let body = |change| peer_change_body(&peer, change);
    let longest = "n".repeat(64);
    for change in [
        PeerChange::Blocked(true),
        PeerChange::Blocked(false),
        PeerChange::Muted(true),
        PeerChange::Muted(false),
        PeerChange::Passed(true),
        PeerChange::Passed(false),
        PeerChange::Favorite(true),
        PeerChange::Favorite(false),
        PeerChange::Name(String::new()),
        PeerChange::Name(longest.clone()),
        PeerChange::Note(String::new()),
        PeerChange::Note("Case\nСохраняется\n".into()),
        PeerChange::Note("😀".repeat(MAX_NOTE_CHARS)),
    ] {
        assert_eq!(body(change.clone()).encode()[2..10], 7u64.to_be_bytes());
        assert!(Body::decode(&body(change.clone()).encode()).ok() == Some(body(change)));
    }
    let good = body(PeerChange::Blocked(true)).encode();
    let with = |at: usize, byte: u8| {
        let mut bytes = good.clone();
        bytes[at] = byte;
        bytes
    };
    for bad in [
        with(1, 0),
        with(1, 7),
        with(10, b'g'),
        with(74, 2),
        good[..good.len() - 1].to_vec(),
        good[..9].to_vec(),
        [good.as_slice(), &[1]].concat(),
        body(PeerChange::Note("😀".repeat(MAX_NOTE_CHARS + 1))).encode(),
        body(PeerChange::Note("hidden\u{202e}".into())).encode(),
        body(PeerChange::Note("tab\t".into())).encode(),
        body(PeerChange::Note("e\u{301}".into())).encode(),
        body(PeerChange::Name(format!("{longest}n"))).encode(),
        body(PeerChange::Name("a\u{202e}b".to_owned())).encode(),
        [&body(PeerChange::Name(String::new())).encode()[..], &[0xff]].concat(),
    ] {
        assert!(Body::decode(&bad).is_err());
    }
    let largest = body(PeerChange::Note("😀".repeat(MAX_NOTE_CHARS))).encode();
    assert_eq!(pad(&largest).len(), 8192);
    assert!(!PeerChange::Muted(true).valid("ab"));
    assert!(PeerChange::Muted(true).valid(&peer));
}

#[test]
fn receipts_are_strict() {
    let receipt = |mailbox: usize, ids: Vec<Vec<u8>>| {
        Body::Receipt(Receipt {
            mailbox: vec![1; mailbox],
            ids,
            refused: Vec::new(),
        })
    };
    for body in [
        receipt(32, vec![vec![2; 16]]),
        receipt(32, vec![vec![2; 16]; MAX_RECEIPT_IDS]),
    ] {
        assert!(Body::decode(&body.encode()).ok() == Some(body));
    }
    let negative = Body::Receipt(Receipt {
        mailbox: vec![1; 32],
        ids: Vec::new(),
        refused: vec![vec![2; 16]],
    });
    assert!(Body::decode(&negative.encode()).ok() == Some(negative));
    for bad in [
        receipt(31, vec![vec![2; 16]]),
        receipt(32, Vec::new()),
        receipt(32, vec![vec![2; 16]; MAX_RECEIPT_IDS + 1]),
        receipt(32, vec![vec![2; 16], vec![2; 15]]),
    ] {
        assert!(Body::decode(&bad.encode()).is_err());
    }
}

#[test]
fn attachments_round_trip_and_refuse_wrong_lengths() {
    let (mut attachment, _) = crate::attachment::seal(b"photo").unwrap();
    attachment.preview = vec![0xff; MAX_PREVIEW_BYTES];
    attachment.mime = "image/jpeg".into();
    (attachment.width, attachment.height) = (4000, 3000);
    let body = Body::Attachment(AttachmentMessage {
        id: [9; 16],
        hlc: 123 << 16,
        attachment,
    });
    assert!(Body::decode(&body.encode()).ok() == Some(body.clone()));
    let forwarded = Body::Forwarded(Box::new(body));
    assert!(Body::decode(&forwarded.encode()).ok() == Some(forwarded));
    let wire = |change: fn(&mut AttachmentWire)| {
        let mut wire = AttachmentWire {
            key: vec![1; 32],
            plaintext_sha256: vec![2; 32],
            blob_sha256: vec![3; 32],
            release_secret: vec![4; 32],
            size: 5,
            preview: Vec::new(),
            mime: String::new(),
            width: 0,
            height: 0,
            message_id: vec![9; 16],
            hlc: Some(123 << 16),
        };
        change(&mut wire);
        assert_eq!(format!("{wire:?}"), "AttachmentWire { .. }");
        Body::decode(&[&[6], wire.encode_to_vec().as_slice()].concat())
    };
    assert!(wire(|_| {}).is_ok());
    assert!(wire(|wire| wire.key.pop().map(drop).unwrap()).is_err());
    assert!(wire(|wire| wire.preview = vec![0; MAX_PREVIEW_BYTES + 1]).is_err());
    assert!(wire(|wire| wire.mime = "a".repeat(MAX_MIME_BYTES + 1)).is_err());
    assert!(wire(|wire| wire.mime = "image/jpeg\n".into()).is_err());
    assert!(wire(|wire| wire.message_id.clear()).is_err());
    assert!(wire(|wire| wire.message_id.pop().map(drop).unwrap()).is_err());
    assert!(wire(|wire| wire.hlc = None).is_err());
    assert!(wire(|wire| wire.hlc = Some(u64::MAX)).is_err());
    assert!(Body::decode(&[6, 0xff]).is_err());
}

#[test]
fn debug_shows_no_text_sender_or_mailbox() {
    let event = Event::Message {
        group: vec![1],
        sender: "peer-of-bob".into(),
        device: vec![2; 32],
        body: Body::text_with_id([1; 16], b"secret text".to_vec()),
    };
    assert_eq!(format!("{event:?}"), "Message { group: [1], .. }");
    let delivery = Delivery {
        mailbox: vec![0xab; 32],
        mls: vec![0; 3],
    };
    assert_eq!(format!("{delivery:?}"), "Delivery { mls_len: 3, .. }");
}

#[test]
fn padding_hides_length_within_size_buckets() {
    for (length, size) in [
        (0, 1024),
        (200, 1024),
        (1020, 1024),
        (1021, 2048),
        (1500, 2048),
        (5000, 8192),
        (64 * 1024 - 4, 64 * 1024),
        (MAX_TEXT_BYTES, 96 * 1024),
        (96 * 1024 - 4, 96 * 1024),
        (96 * 1024 - 3, 128 * 1024),
    ] {
        let plaintext = vec![7u8; length];
        let padded = pad(&plaintext);
        assert_eq!(padded.len(), size, "{length}");
        assert_eq!(unpad(&padded), Some(plaintext.as_slice()));
    }
    assert_eq!(unpad(&[0, 0, 4, 1, 0]), None);
    assert_eq!(unpad(&[0, 0]), None);
    assert_eq!(pad(b"").len(), MIN_PADDED_BYTES);
}

#[test]
fn padding_buckets_fit_mailbox_payload_limits() {
    let (alice_id, alice, alice_profile) = person();
    let (bob_id, bob, bob_profile) = person();
    let profiles = [alice_profile, bob_profile];
    let package = bob.key_package(false).unwrap();
    let (mut group, _) = alice.create_group(&[package], &profiles).unwrap();
    let token = bob_id.sign(
        Domain::WriteToken,
        proto::WriteToken {
            mailbox: vec![0; 32],
            token_key: alice_id.public_key().to_vec(),
            epoch: u32::MAX,
        }
        .encode_to_vec(),
    );
    let payload_size = |group: &mut dyapp_messaging::mls::Group, plaintext_len: usize, floor| {
        let padded = super::pad_from(&vec![0; plaintext_len], floor);
        let ciphertext = group.encrypt(&alice, &padded).unwrap();
        proto::Envelope {
            id: vec![0; 16],
            mailbox: vec![0; 32],
            ciphertext,
            class: proto::EnvelopeClass::Signal.into(),
            write_token: Some(token.clone()),
        }
        .encoded_len()
    };
    let like = payload_size(&mut group, 16, 256);
    // 508 bytes plus the length prefix fills the 512-byte padding bucket.
    let introduction = payload_size(&mut group, 508, 256);
    let ordinary_padding = payload_size(&mut group, 16, MIN_PADDED_BYTES);
    let maximum_text = Body::text_with_id([1; 16], vec![b'x'; MAX_TEXT_BYTES]).encode();
    let large_text = payload_size(&mut group, maximum_text.len(), MIN_PADDED_BYTES);
    assert!(large_text <= 100 * 1024, "large text payload: {large_text}");
    assert!(like <= 1024, "like signed payload: {like}");
    assert!(
        introduction <= 1024,
        "introduction signed payload: {introduction}"
    );
    assert!(
        ordinary_padding > 1024,
        "ordinary padding: {ordinary_padding}"
    );
}
