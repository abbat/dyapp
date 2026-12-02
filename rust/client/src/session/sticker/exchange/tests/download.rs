use super::*;
mod adversarial;
use crate::store::sticker_packs::exchange::download::{
    PackDownloadFailure as Failure, PackDownloadJob,
};

pub(super) fn admitted() -> (
    dyapp_test_support::TestDir,
    Invite,
    std::path::PathBuf,
    Pack,
    PackDownloadJob,
) {
    let (test_dir, mut pair, path) = pair();
    let pack = sticker_packs::tests::pack("Cats");
    let key = selected(&mut pair, &pack);
    let peer = pair.alice_id.peer_id();
    pair.session
        .stage_sticker_pack_request(&peer, &key, &SEAL)
        .unwrap();
    let (mut attachment, _) = crate::attachment::seal(&pack.encode()).unwrap();
    *attachment.release_secret = [0; 32];
    deliver(
        &mut pair,
        &Body::PackAnswer(Box::new(PackAnswer {
            pack_id: *pack.id(),
            attachment,
        })),
        4,
    );
    let job = pair
        .session
        .store
        .due_sticker_pack_downloads(0)
        .unwrap()
        .remove(0);
    (test_dir, pair, path, pack, job)
}

async fn download_count(session: &mut Session, seal_key: &[u8; 32]) -> usize {
    session
        .download_sticker_packs(&mut [], seal_key, || false)
        .await
        .unwrap()
}

fn complete(pair: &mut Invite, job: &PackDownloadJob, pack: &Pack) -> bool {
    pair.session
        .complete_pack_download(pair.group.id(), job, &pack.encode(), &SEAL)
        .unwrap()
}

fn not_saved(pair: &Invite, pack_id: &[u8; 32]) {
    assert!(pair
        .session
        .store
        .saved_sticker_pack(&SEAL, pack_id)
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn offline_failure_survives_restart_and_explicit_retry_finishes_from_saved_file() {
    let (_test_dir_63, mut pair, path, pack, job) = admitted();
    let snapshot = pair.session.store.sealed_device().unwrap();
    let count = pair.session.due_outbound(i64::MAX).unwrap().len();
    assert_eq!(download_count(&mut pair.session, &SEAL).await, 0);
    let state = pair
        .session
        .store
        .sticker_pack_download_state(&job.peer, &job.pack_id)
        .unwrap()
        .unwrap();
    assert_eq!(state.failure, Some(Failure::Fetch));
    assert_eq!(state.attempts, 1);
    assert!(pair
        .session
        .store
        .due_sticker_pack_downloads(state.retry_at_ms - 1)
        .unwrap()
        .is_empty());
    assert_eq!(pair.session.due_outbound(i64::MAX).unwrap().len(), count);
    assert_eq!(pair.session.store.sealed_device().unwrap(), snapshot);
    drop(pair.session);
    let mut session = Session::open(Store::open(&path, &pair.bob_id).unwrap(), &SEAL).unwrap();
    assert_eq!(
        session
            .store
            .sticker_pack_download_state(&job.peer, &job.pack_id)
            .unwrap(),
        Some(state)
    );
    session
        .store
        .retry_sticker_pack_download(&job)
        .unwrap()
        .unwrap();
    session.store.save_sticker_pack(&SEAL, &pack).unwrap();
    assert_eq!(download_count(&mut session, &SEAL).await, 1);
    assert!(session
        .store
        .pending_sticker_pack(&job.peer, &job.pack_id)
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn stop_and_block_prevent_fetch_or_save_without_chat_or_mls_mutation() {
    let (_test_dir_108, mut pair, _, pack, job) = admitted();
    let snapshot = pair.session.store.sealed_device().unwrap();
    assert_eq!(
        pair.session
            .download_sticker_packs(&mut [], &SEAL, || true)
            .await
            .unwrap(),
        0
    );
    assert!(pair
        .session
        .store
        .sticker_pack_download_state(&job.peer, &job.pack_id)
        .unwrap()
        .unwrap()
        .failure
        .is_none());
    pair.session.store.set_blocked(&job.peer, true).unwrap();
    assert_eq!(download_count(&mut pair.session, &SEAL).await, 0);
    assert!(pair
        .session
        .store
        .pending_sticker_pack(&job.peer, pack.id())
        .unwrap()
        .is_none());
    assert!(pair
        .session
        .store
        .saved_sticker_pack(&SEAL, pack.id())
        .unwrap()
        .is_none());
    assert_eq!(pair.session.store.sealed_device().unwrap(), snapshot);
}
