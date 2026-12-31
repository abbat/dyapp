//! Desktop reaction commands bound to the selected identity and MLS group.

use std::path::Path;
use std::sync::Arc;

use dyapp_client::session::Session;
use dyapp_client::store::messages::MessageKey;
use dyapp_identity::network::{self, Settings};
use dyapp_identity::Identity;

use crate::profile;

async fn operate(
    root: &Path,
    dir: &Path,
    identity: &Identity,
    device_key: &Identity,
    key: &MessageKey,
    emoji: &str,
    removed: bool,
) -> Result<super::submission::Submitted, String> {
    let store = super::open(dir, identity)?;
    match store.chat_message(key).map_err(|e| e.to_string())? {
        Some(current) if !current.deleted => {}
        None if store.has_chat_sticker(key).map_err(|e| e.to_string())? => {}
        _ => return Err("unknownMessage".into()),
    }
    let active = network::load(dir, Settings::Active)
        .map_err(|e| e.to_string())?
        .ok_or("notConnected")?;
    let mut node = profile::connect_at(dir, &active).await?;
    let seal_key = crate::sealing_key(root, dir, &store)?;
    let mut session = Session::open_or_create_with_scores(
        store,
        identity,
        device_key,
        &seal_key,
        dyapp_client::contact_verification::scores(dir).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    session
        .submit_reaction(
            std::slice::from_mut(&mut node),
            key,
            emoji,
            removed,
            &seal_key,
        )
        .await
        .map(super::submission::Submitted::from)
        .map_err(|e| e.to_string())
}

/// Add or remove one reaction and return its committed delivery outcome.
#[expect(
    clippy::too_many_arguments,
    reason = "Tauri command arguments mirror the IPC reaction fields"
)]
#[tauri::command]
pub(crate) async fn submit_reaction(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::IdentityState>,
    sessions: tauri::State<'_, super::Sessions>,
    group_id: Vec<u8>,
    target_author: String,
    message_id: [u8; 16],
    emoji: String,
    removed: bool,
) -> Result<super::submission::Submitted, String> {
    if group_id.len() != 16 {
        return Err("groupId".into());
    }
    let lease = state.lease()?;
    let (identity, dir) = lease.active().clone();
    let root = crate::config_dir(&app)?;
    let sessions = Arc::clone(&sessions.0);
    let key = MessageKey {
        group: group_id,
        author: target_author,
        id: message_id,
    };
    tauri::async_runtime::spawn_blocking(move || {
        let _lease = lease;
        let _session = sessions.lock().map_err(|e| e.to_string())?;
        let device = crate::device_key(&root, &dir, &identity)?;
        tauri::async_runtime::block_on(operate(
            &root, &dir, &identity, &device, &key, &emoji, removed,
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}
