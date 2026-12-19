const REPORT_PROBLEM_URL: &str = "https://github.com/abbat/dyapp/issues/new/choose";

#[tauri::command]
pub(crate) async fn open_report_problem() -> Result<Option<&'static str>, String> {
    #[cfg(feature = "ui-smoke")]
    if crate::ui_smoke::window::ensure_test().is_ok() {
        return open_with(|url| Ok(Some(url)));
    }
    open_with(|url| open::that(url).map(|()| None)).map_err(|error| error.to_string())
}

fn open_with<T, E>(open: impl FnOnce(&'static str) -> Result<T, E>) -> Result<T, E> {
    open(REPORT_PROBLEM_URL)
}

#[cfg(test)]
mod tests {
    #[test]
    fn reports_use_only_the_project_issue_form() {
        let result = super::open_with(|url| {
            assert_eq!(url, "https://github.com/abbat/dyapp/issues/new/choose");
            Err::<(), _>("browser unavailable")
        });
        assert_eq!(result, Err("browser unavailable"));
    }
}
