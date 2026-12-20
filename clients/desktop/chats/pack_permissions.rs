//! Owner-scoped local sticker permission changes.
use std::sync::Arc;

#[tauri::command]
pub(crate) async fn forget_shared_sticker_packs(
    state: tauri::State<'_, crate::IdentityState>,
    sessions: tauri::State<'_, super::Sessions>,
    peer_id: String,
) -> Result<(), String> {
    let lease = state.lease()?;
    let (identity, dir) = lease.active().clone();
    let sessions = Arc::clone(&sessions.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _lease = lease;
        let _session = sessions.lock().map_err(|e| e.to_string())?;
        super::open_visible_chat(&dir, &identity, &peer_id)?
            .forget_shared_sticker_packs(&peer_id)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
