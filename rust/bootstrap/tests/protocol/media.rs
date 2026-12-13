//! Client media calls: listed blobs and attachments are put, read back and released.
use super::chat::Person;
use super::*;
use dyapp_client::attachment;
use dyapp_client::chat::{self, Body, Event};
use dyapp_client::interactions::Kind;
use dyapp_client::media_ownership::{Intent, Replaced};
use dyapp_client::publish;
use dyapp_client::session::Session;
use dyapp_client::store::Store;
use dyapp_client::Error;
use std::slice::from_mut;

const SEAL: [u8; 32] = [6; 32];

/// Leaves only `hashes` listed under the current publication intent, as a node losing blobs would.
async fn keep_only(node: &mut dyapp_client::Node, owner: &Identity, hashes: Vec<Vec<u8>>) {
    let state = node
        .media_keep_state(owner, dyapp_client::now())
        .await
        .unwrap();
    let intent = Intent {
        profile_hash: state.intent_hash().unwrap(),
        pending: state.pending(),
    };
    let replaced = node
        .replace_media_keep(owner, &state, hashes, intent, dyapp_client::now())
        .await
        .unwrap();
    assert!(matches!(replaced, Replaced::Applied { .. }));
}

async fn media_node() -> Multiaddr {
    media_node_at(10).await
}

pub(super) async fn media_node_at(media_requests_per_second: u32) -> Multiaddr {
    start_config(|config| {
        config.roles = vec![Role::Store, Role::Media];
        config.limits.requests_per_second = 1000;
        config.limits.media_requests_per_second = media_requests_per_second;
        config.limits.min_free_mb = 0;
        config.limits.require_write_tokens = false;
    })
    .await
}

#[tokio::test]
async fn the_daily_keep_puts_back_a_lost_photo_of_the_live_profile() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let address = media_node_at(1000).await;
    let connect = || {
        dyapp_client::Node::connect(
            address.clone(),
            std::sync::Arc::new(dyapp_p2p_net::Protocols::public()),
        )
    };
    let (mut node, mut reader) = (connect().await.unwrap(), connect().await.unwrap());
    let owner = Identity::try_generate().unwrap();
    let mut store = Store::open(&test_dir.path().join("photo-keep.db"), &owner).unwrap();
    let (full, thumbnail) = (vec![0xFF, 0xD8, 0xFF, 1], vec![0xFF, 0xD8, 0xFF, 2]);
    let draft = store.add_profile_photo(&full, &thumbnail).unwrap();
    let published = publish::publish(&store, &mut node, &owner, &draft)
        .await
        .unwrap();
    let photo = published.photos[0].clone();
    let hash: [u8; 32] = photo.full[0].clone().try_into().unwrap();
    let small = vec![photo.thumbnail.clone()];
    let now = 1_000_000;

    // The node dropped the full image from the list of the live profile.
    keep_only(&mut node, &owner, small.clone()).await;
    assert!(reader.get_media(&hash).await.is_err());
    publish::refresh_photos(&store, &mut node, &owner, now)
        .await
        .unwrap();
    assert_eq!(reader.get_media(&hash).await.unwrap(), full);

    // Within a day nothing is sent, so the next loss stays until the day has passed.
    keep_only(&mut node, &owner, small).await;
    publish::refresh_photos(&store, &mut node, &owner, now + 86_399)
        .await
        .unwrap();
    assert!(reader.get_media(&hash).await.is_err());

    // An unpublished removal changes nothing for readers of the live profile.
    assert_eq!(
        store.remove_profile_photo(0).unwrap().photos,
        [] as [dyapp_profile::Photo; 0]
    );
    publish::refresh_photos(&store, &mut node, &owner, now + 86_400)
        .await
        .unwrap();
    assert_eq!(reader.get_media(&hash).await.unwrap(), full);
}

#[tokio::test]
async fn six_photos_fit_the_default_rate_of_a_node() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let address = media_node().await;
    let protocols = std::sync::Arc::new(dyapp_p2p_net::Protocols::public());
    let mut node = dyapp_client::Node::connect(address, protocols)
        .await
        .unwrap();
    let owner = Identity::try_generate().unwrap();
    let mut store = Store::open(&test_dir.path().join("six-photos.db"), &owner).unwrap();
    for seed in 1..=6 {
        store
            .add_profile_photo(&[0xFF, 0xD8, 0xFF, seed], &[0xFF, 0xD8, 0xFF, 0x10 + seed])
            .unwrap();
    }
    let draft = store.profile_draft().unwrap().unwrap();
    publish::publish(&store, &mut node, &owner, &draft)
        .await
        .unwrap();
}

#[tokio::test]
async fn profile_photos_reach_readers_and_leave_with_the_profile() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let address = media_node().await;
    let connect = || {
        dyapp_client::Node::connect(
            address.clone(),
            std::sync::Arc::new(dyapp_p2p_net::Protocols::public()),
        )
    };
    let (mut node, mut reader) = (connect().await.unwrap(), connect().await.unwrap());
    let owner = Identity::try_generate().unwrap();
    let mut store = Store::open(&test_dir.path().join("profile-photos.db"), &owner).unwrap();
    let (full, thumbnail) = (vec![0xFF, 0xD8, 0xFF, 1], vec![0xFF, 0xD8, 0xFF, 2]);

    let draft = store.add_profile_photo(&full, &thumbnail).unwrap();
    let published = publish::publish(&store, &mut node, &owner, &draft)
        .await
        .unwrap();
    let seen = reader.get_profile(&owner.peer_id()).await.unwrap().profile;
    assert_eq!(seen.photos, published.photos);
    let photo = &seen.photos[0];
    let hash: [u8; 32] = photo.full[0].clone().try_into().unwrap();
    let small: [u8; 32] = photo.thumbnail.clone().try_into().unwrap();
    assert_eq!(reader.get_media(&hash).await.unwrap(), full);
    assert_eq!(reader.get_media(&small).await.unwrap(), thumbnail);

    // A republish finds the blobs held; a failed publish left another list behind.
    let published = publish::publish(&store, &mut node, &owner, &published)
        .await
        .unwrap();
    let kept = vec![published.photos[0].thumbnail.clone()];
    keep_only(&mut node, &owner, kept).await;

    let draft = store.remove_profile_photo(0).unwrap();
    assert!(store.has_profile_photos().unwrap());
    publish::publish(&store, &mut node, &owner, &draft)
        .await
        .unwrap();
    assert!(!store.has_profile_photos().unwrap());
    assert!(matches!(
        reader.get_media(&hash).await,
        Err(Error::Status(Status::NotFound))
    ));

    // Withdrawing takes the photos off the node with the profile.
    let draft = store.add_profile_photo(&full, &thumbnail).unwrap();
    let published = publish::publish(&store, &mut node, &owner, &draft)
        .await
        .unwrap();
    assert_eq!(reader.get_media(&hash).await.unwrap(), full);
    publish::withdraw(&store, &mut node, &owner, &published)
        .await
        .unwrap();
    assert!(matches!(
        reader.get_media(&hash).await,
        Err(Error::Status(Status::NotFound))
    ));
}

#[tokio::test]
async fn client_keeps_attaches_reads_and_releases_media() {
    let address = media_node().await;
    let mut node = dyapp_client::Node::connect(
        address,
        std::sync::Arc::new(dyapp_p2p_net::Protocols::public()),
    )
    .await
    .unwrap();
    let owner = Identity::try_generate().unwrap();

    // A kept blob is accepted, read back whole and checked against its hash.
    let photo = b"profile photo".to_vec();
    let hash = dyapp_identity::sha256(&photo);
    node.keep_media(&owner, 1, vec![hash.to_vec()], dyapp_client::now())
        .await
        .unwrap();
    node.put_media(&owner.peer_id(), photo.clone())
        .await
        .unwrap();
    assert_eq!(node.get_media(&hash).await.unwrap(), photo);
    assert!(matches!(
        node.put_media(&owner.peer_id(), b"unlisted".to_vec()).await,
        Err(Error::Status(_))
    ));

    // An attachment blob is put after its attach and dropped once released.
    let (sealed, blob) = attachment::seal(b"chat photo").unwrap();
    assert_eq!(
        node.attach_media(&owner, &sealed, dyapp_client::now())
            .await
            .unwrap(),
        [sealed.blob_sha256.to_vec()]
    );
    node.put_media(&owner.peer_id(), blob.clone())
        .await
        .unwrap();
    let fetched = node.get_media(&sealed.blob_sha256).await.unwrap();
    assert_eq!(attachment::open(&sealed, &fetched).unwrap(), b"chat photo");
    node.release_media(&sealed.release_secret).await.unwrap();
    assert!(matches!(
        node.get_media(&sealed.blob_sha256).await,
        Err(Error::Status(Status::NotFound))
    ));
    assert!(matches!(
        node.release_media(&sealed.release_secret).await,
        Err(Error::Status(Status::NotFound))
    ));
}

fn near_limit_sticker_pack() -> dyapp_client::sticker_pack::Pack {
    use dyapp_bootstrap::replication::MEDIA_MAX_BYTES;
    use dyapp_client::sticker_manifest::MAX_STICKER_BYTES;

    #[derive(prost::Message)]
    struct PeerPack {
        #[prost(bytes = "vec", tag = "1")]
        manifest: Vec<u8>,
        #[prost(bytes = "vec", repeated, tag = "2")]
        files: Vec<Vec<u8>>,
    }

    // Use a standard RIFF padding chunk so the fixture carries real decodable pixels.
    let mut image =
        include_bytes!("../../../../tests/fuzz/corpus/sticker_webp/lossy.webp").to_vec();
    let image_bytes = MAX_STICKER_BYTES - 512;
    let padding = u32::try_from(image_bytes - image.len() - 8).unwrap();
    image[4..8].copy_from_slice(&u32::try_from(image_bytes - 8).unwrap().to_le_bytes());
    image.extend_from_slice(b"JUNK");
    image.extend_from_slice(&padding.to_le_bytes());
    image.resize(image_bytes, 0);

    let count = MEDIA_MAX_BYTES / MAX_STICKER_BYTES;
    let hash = dyapp_identity::hex(&dyapp_identity::sha256(&image));
    let stickers: Vec<_> = (0..count)
        .map(|index| {
            serde_json::json!({
                "file": format!("{index}.webp"),
                "sha256": hash,
                "emoji": "🐱",
            })
        })
        .collect();
    let manifest = serde_json::to_vec(
        &serde_json::json!({"format": 1, "name": "Transport fixture", "stickers": stickers}),
    )
    .unwrap();
    let id = dyapp_identity::sha256(&manifest);
    let bytes = PeerPack {
        manifest,
        files: vec![image; count],
    }
    .encode_to_vec();
    dyapp_client::sticker_pack::from_peer(&bytes, &id).unwrap()
}

fn attachment_owner_charge(storage: &std::path::Path, owner: &str, hash: &[u8]) -> usize {
    let db = rusqlite::Connection::open_with_flags(
        storage.join("media.db"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let cost: i64 = db
        .query_row(
            "SELECT `blobs`.`cost` FROM `blobs` JOIN `attachments` ON `blobs`.`owner` = `attachments`.`slot` WHERE `attachments`.`owner` = ?1 AND `blobs`.`hash` = ?2",
            rusqlite::params![owner, hash],
            |row| row.get(0),
        )
        .unwrap();
    usize::try_from(cost).unwrap()
}

#[tokio::test]
async fn near_limit_sticker_pack_upload_records_the_sharded_owner_charge() {
    use dyapp_bootstrap::replication::{MEDIA_MAX_BYTES, MEDIA_OBJECT_BYTES};

    let (address, _, service) = start_config_with_service(|config| {
        config.roles = vec![Role::Store, Role::Media];
        config.limits.min_free_mb = 0;
    })
    .await;
    let mut node = dyapp_client::Node::connect(
        address,
        std::sync::Arc::new(dyapp_p2p_net::Protocols::public()),
    )
    .await
    .unwrap();
    let owner = Identity::try_generate().unwrap();
    let pack = near_limit_sticker_pack();
    let plaintext = pack.encode();
    let (descriptor, blob) = attachment::seal(&plaintext).unwrap();
    let blob_bytes = blob.len();
    assert!((MEDIA_MAX_BYTES - 16 * 1024..=MEDIA_MAX_BYTES).contains(&blob_bytes));

    node.attach_media(&owner, &descriptor, dyapp_client::now())
        .await
        .unwrap();
    node.put_media(&owner.peer_id(), blob).await.unwrap();

    let manifest = service
        .media
        .as_ref()
        .unwrap()
        .manifest(&descriptor.blob_sha256)
        .unwrap()
        .expect("near-limit upload must be sharded");
    assert_eq!(manifest.length, u64::try_from(blob_bytes).unwrap());
    assert_eq!(manifest.shard_hashes.len(), 10); // Six data and four parity shards.
    let cost = attachment_owner_charge(
        &service.config.storage.dir,
        &owner.peer_id(),
        &descriptor.blob_sha256,
    );
    assert_eq!(cost, (blob_bytes * 10).div_ceil(6));
    assert!((10 * MEDIA_OBJECT_BYTES - 32 * 1024..=10 * MEDIA_OBJECT_BYTES).contains(&cost));
    eprintln!("sticker pack ciphertext: {blob_bytes} bytes, node owner charge: {cost} bytes");
    let received = node.get_media(&descriptor.blob_sha256).await.unwrap();
    let opened = attachment::open(&descriptor, &received).unwrap();
    let restored = dyapp_client::sticker_pack::from_peer(&opened, pack.id()).unwrap();
    assert_eq!(restored.encode(), plaintext);
}

#[tokio::test]
async fn an_attachment_reaches_the_member_while_the_node_holds_only_ciphertext() {
    let address = media_node().await;
    let mut alice = Person::new(&address).await;
    let mut bob = Person::new(&address).await;
    let bob_owner = bob.identity.peer_id();
    let (_test_dir, mut alice_session, mut bob_session, profiles, group_id) =
        open_media_chat(&mut alice, &mut bob, &bob_owner).await;
    match_media_chat(
        &mut alice,
        &mut bob,
        &mut alice_session,
        &mut bob_session,
        &profiles,
        &group_id,
    )
    .await;
    let photo = b"a photo only bob may see".repeat(4096);
    let (sent, sent_id) =
        send_photo_attachment(&mut alice_session, &mut alice, &bob_owner, &photo).await;
    assert_attachment_ciphertext(&mut bob, &sent, &photo).await;
    receive_photo_attachment(
        &mut bob,
        &mut bob_session,
        &profiles,
        &sent,
        sent_id,
        &photo,
    )
    .await;
}

async fn media_profiles(
    alice: &mut Person,
    bob: &mut Person,
    bob_owner: &str,
) -> Vec<dyapp_profile::VerifiedProfile> {
    chat::publish_key_packages(&mut bob.node, &bob.device_key, &bob.device, bob_owner, 1)
        .await
        .unwrap();
    let mut profiles = Vec::new();
    for owner in [alice.identity.peer_id(), bob_owner.to_owned()] {
        profiles.push(alice.node.get_profile(&owner).await.unwrap());
    }
    profiles
}

async fn open_media_chat(
    alice: &mut Person,
    bob: &mut Person,
    bob_owner: &str,
) -> (
    dyapp_test_support::TestDir,
    Session,
    Session,
    Vec<dyapp_profile::VerifiedProfile>,
    Vec<u8>,
) {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let profiles = media_profiles(alice, bob, bob_owner).await;
    let alice_mailbox = alice.mailbox();
    let (group, welcome) = chat::invite(&mut alice.node, &alice.device, &alice_mailbox, &profiles)
        .await
        .unwrap();
    chat::send(&mut alice.node, &welcome).await.unwrap();
    let group_id = group.id().to_vec();
    let mut store = Store::open(&test_dir.path().join("media-alice.db"), &alice.identity).unwrap();
    let sealed = alice.device.seal(&SEAL).unwrap();
    store
        .stage_group(&group, &profiles[1], &sealed, &[])
        .unwrap();
    let alice_session = Session::open(store, &SEAL).unwrap();
    let mut store = Store::open(&test_dir.path().join("media-bob.db"), &bob.identity).unwrap();
    store
        .stage_outbound(&bob.device.seal(&SEAL).unwrap(), &[])
        .unwrap();
    let bob_session = Session::open(store, &SEAL).unwrap();
    (test_dir, alice_session, bob_session, profiles, group_id)
}

pub(super) async fn match_media_chat(
    alice: &mut Person,
    bob: &mut Person,
    alice_session: &mut Session,
    bob_session: &mut Session,
    profiles: &[dyapp_profile::VerifiedProfile],
    group_id: &[u8],
) {
    bob_session
        .receive(from_mut(&mut bob.node), &bob.device_key, profiles, &SEAL)
        .await
        .unwrap();
    // A match opens the chat: an attachment is no message request.
    alice_session
        .interact(from_mut(&mut alice.node), group_id, Kind::Like, &SEAL)
        .await
        .unwrap();
    bob_session
        .interact(from_mut(&mut bob.node), group_id, Kind::Like, &SEAL)
        .await
        .unwrap();
    bob_session
        .receive(from_mut(&mut bob.node), &bob.device_key, profiles, &SEAL)
        .await
        .unwrap();
    alice_session
        .receive(
            from_mut(&mut alice.node),
            &alice.device_key,
            profiles,
            &SEAL,
        )
        .await
        .unwrap();
}

async fn send_photo_attachment(
    session: &mut Session,
    alice: &mut Person,
    bob_owner: &str,
    photo: &[u8],
) -> (attachment::Attachment, [u8; 16]) {
    let (mut sent, sealed) = attachment::seal(photo).unwrap();
    sent.preview = b"preview".to_vec();
    sent.mime = "image/jpeg".into();
    let sent_id = session
        .send_attachment_to(
            from_mut(&mut alice.node),
            &alice.identity,
            bob_owner,
            &sent,
            &sealed,
            &SEAL,
        )
        .await
        .unwrap();
    let own = session.store().current_chat_attachments(bob_owner).unwrap();
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].key.id, sent_id);
    assert_eq!(
        own[0].delivery,
        Some(dyapp_client::store::messages::DeliveryState::NodeAccepted)
    );
    (sent, sent_id)
}

async fn assert_attachment_ciphertext(
    bob: &mut Person,
    sent: &attachment::Attachment,
    photo: &[u8],
) {
    let sealed = bob.node.get_media(&sent.blob_sha256).await.unwrap();
    assert!(!sealed.windows(16).any(|window| photo.starts_with(window)));
    assert!(!sealed
        .windows(32)
        .any(|window| window == sent.key.as_slice()));
}

async fn receive_photo_attachment(
    bob: &mut Person,
    session: &mut Session,
    profiles: &[dyapp_profile::VerifiedProfile],
    sent: &attachment::Attachment,
    sent_id: [u8; 16],
    photo: &[u8],
) {
    let events = session
        .receive(from_mut(&mut bob.node), &bob.device_key, profiles, &SEAL)
        .await
        .unwrap();
    let [Event::Message {
        body: Body::Attachment(received),
        ..
    }] = events.as_slice()
    else {
        panic!("expected one attachment, got {events:?}");
    };
    assert_eq!(received.id, sent_id);
    assert!(received.hlc > 0);
    assert_eq!(&received.attachment, sent);
    assert_eq!(
        attachment::fetch(from_mut(&mut bob.node), &received.attachment)
            .await
            .unwrap(),
        photo
    );
    bob.node
        .release_media(&received.attachment.release_secret)
        .await
        .unwrap();
}
