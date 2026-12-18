/// Locale flags: pseudo-localization (`--pseudo-locale`), then the smoke-only Russian override.
#[tauri::command]
pub(crate) fn locale_options() -> [bool; 2] {
    let pseudo = std::env::args().any(|arg| arg == "--pseudo-locale");
    #[cfg(feature = "ui-smoke")]
    let russian = ui_test_russian();
    #[cfg(not(feature = "ui-smoke"))]
    let russian = false;
    [pseudo, russian]
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum MenuLanguage {
    En,
    Ru,
}

#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command state and request values by value"
)]
pub(crate) fn set_text_menu_language(webview: tauri::WebviewWindow, language: MenuLanguage) {
    #[cfg(target_os = "linux")]
    {
        use tauri::Manager;

        if webview.label() != "main" {
            return;
        }
        webview
            .state::<crate::context_menu::Language>()
            .set_russian(matches!(language, MenuLanguage::Ru));
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (webview, language);
}

/// The bundle version from `tauri.conf.json`, the same string as the release artifact.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command state and request values by value"
)]
pub(crate) fn app_version(app: tauri::AppHandle) -> String {
    app.package_info().version.to_string()
}

#[cfg(feature = "ui-smoke")]
pub(crate) fn ui_test_russian() -> bool {
    std::env::args().any(|arg| arg == "--ui-test")
        && std::env::args().any(|arg| arg == "--ui-test-ru")
}
