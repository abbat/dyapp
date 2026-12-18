const REPORT_PROBLEM_URL: &str = "https://github.com/abbat/dyapp/issues/new/choose";

#[tauri::command]
pub(crate) async fn open_report_problem() -> Result<(), String> {
    open_with(open::that).map_err(|error| error.to_string())
}

fn open_with<E>(open: impl FnOnce(&'static str) -> Result<(), E>) -> Result<(), E> {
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
