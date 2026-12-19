//! Desktop application events after launch.

#[cfg(target_os = "macos")]
use super::tray;
#[cfg(all(target_os = "macos", feature = "ui-smoke"))]
use super::ui_smoke;
use super::{config_dir, node_usage_commands, window};
use tauri::Manager;

pub(super) fn run_event(app: &tauri::AppHandle, event: &tauri::RunEvent) {
    #[cfg(target_os = "macos")]
    if let tauri::RunEvent::Reopen { .. } = event {
        #[cfg(feature = "ui-smoke")]
        let _ = ui_smoke::window::marker(app, "dock-reopened");
        tray::show(app);
    }
    if let tauri::RunEvent::Resumed = event {
        tauri::async_runtime::spawn(async {
            let _ = dyapp_client::contact_verification::resume_all().await;
        });
    }
    if let tauri::RunEvent::Exit = event {
        node_usage_commands::shutdown(app);
        if let Ok(config) = config_dir(app) {
            window::save(&app.state::<window::WindowState>(), &config);
        }
    }
}
