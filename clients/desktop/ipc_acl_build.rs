use std::{
    env, fs,
    path::{Path, PathBuf},
};

// This allowlist is separate from the dispatcher so registering a command cannot grant access.
const WEBVIEW_COMMANDS: &[&str] = &[
    "identity_state",
    "storage_options",
    "list_identities",
    "identity_avatar",
    "select_identity",
    "create_identity",
    "remove_identity",
    "load_network",
    "save_network_draft",
    "check_connection",
    "cancel_connection_check",
    "activate_connection",
    "connect_network",
    "profile_scales",
    "profile_editor_input",
    "pasted_employer_names",
    "place_countries",
    "place_name",
    "search_places",
    "load_profile",
    "save_profile",
    "fetch_peer_photos",
    "peer_photo",
    "peer_photo_auto",
    "photo_picked_byte_limit",
    "photo_decode_plan",
    "check_picked_image",
    "add_profile_photo",
    "remove_profile_photo",
    "move_profile_photo",
    "profile_photo",
    "own_avatar",
    "solve_profile",
    "cancel_profile_solve",
    "publish_profile",
    "resume_profile_publication",
    "cancel_pending_publication",
    "hide_profile",
    "prepare_search_recovery",
    "confirm_search_recovery",
    "retry_search_recovery",
    "dismiss_search_recovery",
    "withdraw_profile",
    "send_search_profile",
    "search_profiles",
    "confirm_contact",
    "contact_safety_number",
    "contact_safety_qr",
    "contact_verified",
    "unverify_contact",
    "contact_new_device",
    "acknowledge_new_device",
    "contact_qr_frame_size",
    "scan_contact_qr",
    "copy_safety_number",
    "clear_safety_clipboard",
    "start_link",
    "cancel_link",
    "poll_link",
    "link_pending",
    "linked_device",
    "prepare_link_review",
    "preview_link_review",
    "confirm_link_review",
    "link_review_photo",
    "resume_link_review",
    "dismiss_link_review",
    #[cfg(feature = "ui-smoke")]
    "ui_test_link_code",
    "check_link_code",
    "list_devices",
    "send_link",
    "revoke_device",
    "block_peer",
    "peer_likes",
    "like_peer",
    "prepare_profile_view",
    "submit_profile_view",
    "retire_profile_view",
    "received_profile_views",
    "liked_you",
    "shared_profile",
    "share_profile",
    "saved_profile_page",
    "favorite_state",
    "set_favorite",
    "contact_note",
    "set_contact_note",
    "import_sticker_pack",
    "saved_sticker_packs",
    "remove_saved_sticker_pack",
    "receive_mail",
    "chat_composer",
    "chat_rows",
    "chat_history",
    "groups",
    "group",
    "group_members",
    "group_history",
    "mark_group_reactions_read",
    "create_group",
    "join_group",
    "add_group_member",
    "remove_group_member",
    "ban_group_member",
    "set_group_member_role",
    "create_group_invite",
    "approve_group_join_request",
    "pending_group_invites",
    "chat_sticker_frame",
    "saved_sticker_page",
    "recent_sticker_page",
    "send_saved_sticker",
    "chat_sticker_pack_status",
    "change_sticker_pack_request",
    "chat_photo_original",
    "chat_photo_auto",
    "auto_download_mode",
    "set_auto_download_mode",
    "media_cache",
    "change_media_cache",
    "send_chat_text",
    "forward_chat_text",
    "send_chat_photo",
    "announce_presence",
    "contact_names",
    "set_contact_name",
    "edit_chat_text",
    "delete_chat_text",
    "submit_reaction",
    "clear_chat",
    "forget_shared_sticker_packs",
    "mark_chat_read",
    "send_read_receipts",
    "privacy_settings",
    "set_privacy",
    "blocked_peers",
    "unblock_peer",
    "set_muted",
    "passed_peers",
    "pass_peer",
    "load_node_settings",
    "save_node_settings",
    "apply_node",
    "node_status",
    "storage_usage",
    "status",
    "locale_options",
    "set_text_menu_language",
    "app_version",
    "open_privacy_manual",
    "open_report_problem",
    "update_state",
    "update_set_interval",
    "update_check",
    "update_dismiss",
    "update_open_release",
    #[cfg(feature = "ui-smoke")]
    "ui_test_update_offer",
    #[cfg(feature = "ui-smoke")]
    "ui_test_mode",
    #[cfg(feature = "ui-smoke")]
    "ui_test_existing",
    #[cfg(feature = "ui-smoke")]
    "ui_test_step",
    #[cfg(feature = "ui-smoke")]
    "ui_test_shot",
    #[cfg(feature = "ui-smoke")]
    "ui_test_pixels",
    #[cfg(feature = "ui-smoke")]
    "ui_test_window",
    #[cfg(feature = "ui-smoke")]
    "ui_test_transition",
    #[cfg(feature = "ui-smoke")]
    "ui_test_hide",
    #[cfg(all(feature = "ui-smoke", target_os = "linux"))]
    "ui_test_tray_status",
    #[cfg(feature = "ui-smoke")]
    "ui_test_restored",
    #[cfg(all(feature = "ui-smoke", not(target_os = "linux")))]
    "ui_test_click_notice",
    #[cfg(feature = "ui-smoke")]
    "ui_test_focus",
    #[cfg(all(feature = "ui-smoke", any(target_os = "linux", target_os = "windows")))]
    "ui_test_key",
    #[cfg(all(feature = "ui-smoke", any(target_os = "linux", target_os = "windows")))]
    "ui_test_paste_fixture",
    #[cfg(all(feature = "ui-smoke", target_os = "windows"))]
    "ui_test_forced_colors",
    #[cfg(all(feature = "ui-smoke", target_os = "linux"))]
    "ui_test_text_menu",
    #[cfg(feature = "ui-smoke")]
    "ui_test_result",
    #[cfg(all(feature = "ui-smoke", target_os = "linux", debug_assertions))]
    "ui_test_video_frames",
    "set_tray",
    "quit",
];

fn config_path(path: &Path) -> &'static str {
    Box::leak(path.to_string_lossy().replace('\\', "/").into_boxed_str())
}

fn desktop_acl() -> Result<tauri_build::Attributes, Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=../desktop/ipc_acl_build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("Missing OUT_DIR")?);
    let permission = out.join("desktop-main-permission.toml");
    let capability = out.join("desktop-main-capability.json");
    fs::write(
        &permission,
        format!("[[permission]]\nidentifier = \"main-commands\"\ncommands.allow = {WEBVIEW_COMMANDS:?}\n"),
    )?;
    fs::write(
        &capability,
        r#"{"identifier":"desktop-main","local":true,"webviews":["main"],"permissions":["main-commands"]}"#,
    )?;
    Ok(tauri_build::Attributes::new()
        .app_manifest(
            tauri_build::AppManifest::new().permissions_path_pattern(config_path(&permission)),
        )
        .capabilities_path_pattern(config_path(&capability)))
}
