use super::*;

fn sample(emoji: &str) -> Reaction {
    Reaction {
        group_id: [1; 16],
        author: "a".repeat(64),
        message_id: [2; 16],
        operation_id: [3; 16],
        reactor: "b".repeat(64),
        device: [4; 32],
        hlc: 7,
        removed: false,
        emoji: emoji.into(),
    }
}

fn wire() -> Wire {
    Wire::decode(sample("👍").encode().unwrap().as_slice()).unwrap()
}

#[test]
fn inventory_roundtrips_and_outer_body_uses_tag17() {
    for emoji in EMOJI {
        let reaction = sample(emoji);
        assert_eq!(
            Reaction::decode(&reaction.encode().unwrap()).unwrap(),
            reaction
        );
    }
    let body = super::super::Body::Reaction(Box::new(sample("❤️")));
    let encoded = body.encode();
    assert_eq!(encoded.first(), Some(&17));
    assert!(super::super::Body::decode(&encoded).unwrap() == body);
    for tag in [7, 16, 18] {
        assert!(super::super::Body::decode(
            &[vec![tag], encoded.get(1..).unwrap_or_default().to_vec()].concat(),
        )
        .is_err());
    }
}

#[test]
fn malformed_unknown_trailing_and_noncanonical_bytes_fail() {
    for bytes in [vec![], vec![0xff], vec![0; MAX_BYTES + 1]] {
        assert!(Reaction::decode(&bytes).is_err());
    }
    let mut truncated = sample("👍").encode().unwrap();
    truncated.pop();
    assert!(Reaction::decode(&truncated).is_err());
    let mut trailing = sample("👍").encode().unwrap();
    trailing.push(0);
    assert!(Reaction::decode(&trailing).is_err());
    let mut unknown = sample("👍").encode().unwrap();
    unknown.extend_from_slice(&[0x80, 0x01, 0x01]);
    assert!(Reaction::decode(&unknown).is_err());

    let mut noncanonical = sample("👍").encode().unwrap();
    let tag = noncanonical
        .windows(2)
        .position(|window| window == [0x38, 0x07])
        .unwrap();
    noncanonical.splice(tag..tag + 2, [0x38, 0x87, 0x00]);
    assert!(Reaction::decode(&noncanonical).is_err());
}

#[test]
fn every_invalid_field_is_rejected_on_decode() {
    for change in [
        |wire: &mut Wire| wire.group_id.clear(),
        |wire: &mut Wire| wire.author = "not a peer".into(),
        |wire: &mut Wire| wire.message_id.clear(),
        |wire: &mut Wire| wire.operation_id.clear(),
        |wire: &mut Wire| wire.reactor = "A".repeat(64),
        |wire: &mut Wire| wire.device.clear(),
        |wire: &mut Wire| wire.hlc = u64::MAX,
        |wire: &mut Wire| wire.emoji = "🚀".into(),
        |wire: &mut Wire| wire.emoji = "❤".into(),
        |wire: &mut Wire| wire.emoji.clear(),
    ] {
        let mut wire = wire();
        change(&mut wire);
        assert!(Reaction::decode(&wire.encode_to_vec()).is_err());
    }
}

#[test]
fn encode_rejects_invalid_fields_and_oversized_emoji() {
    let mut custom = sample("🚀");
    assert!(custom.encode().is_err());
    custom = sample("👍");
    custom.author = "invalid".into();
    assert!(custom.encode().is_err());
    custom = sample(&"❤️".repeat(22));
    assert!(custom.encode().is_err());
}
