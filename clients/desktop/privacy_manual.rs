const MANUAL_EN: &str = "https://github.com/abbat/dyapp/blob/main/docs/manuals/privacy.md";
const MANUAL_RU: &str = "https://github.com/abbat/dyapp/blob/main/docs/manuals/privacy.ru.md";

fn manual_url(language: &str) -> Result<&'static str, String> {
    match language {
        "en" => Ok(MANUAL_EN),
        "ru" => Ok(MANUAL_RU),
        _ => Err("unsupported privacy manual language".into()),
    }
}

#[tauri::command]
pub(crate) async fn open_privacy_manual(language: String) -> Result<Option<&'static str>, String> {
    let url = manual_url(&language)?;
    #[cfg(feature = "ui-smoke")]
    if std::env::args().any(|arg| arg == "--ui-test") {
        crate::ui_smoke::window::ensure_test()?;
        return Ok(Some(url));
    }
    open::that(url).map_err(|error| error.to_string())?;
    Ok(None)
}
