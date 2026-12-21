//! Native smoke output for the shared messaging stages.

use std::sync::Arc;

/// Native test collector for the fixed, data-free mail stage records.
#[uniffi::export(with_foreign)]
pub trait MobileMailDiagnostics: Send + Sync {
    /// Record one stage, duration and bounded result code.
    fn record(&self, line: String);
}

/// Enables the process-local collector in a native smoke build.
#[uniffi::export]
pub fn enable_mail_diagnostics(sink: Arc<dyn MobileMailDiagnostics>) {
    dyapp_client::session::diagnostics::enable(move |line| sink.record(line));
}
