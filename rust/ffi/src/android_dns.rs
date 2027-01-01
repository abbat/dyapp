//! Debug-only Android DNS and application-context probes.

use crate::CoreError;

/// Whether application startup supplied a live Java VM and application context.
#[must_use]
#[uniffi::export]
pub fn android_context_ready() -> bool {
    #[cfg(target_os = "android")]
    {
        let context = ndk_context::android_context();
        !context.vm().is_null() && !context.context().is_null()
    }
    #[cfg(not(target_os = "android"))]
    {
        false
    }
}

/// Resolve a controlled hostname or prove literal TCP use with unavailable DNS.
///
/// # Errors
/// Returns an invalid address, DNS lookup, timeout or literal connection error.
#[uniffi::export]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI lifts owned arguments"
)]
pub fn android_dns_probe(
    name_server: Option<String>,
    hostname: String,
    expected: String,
    literal: String,
) -> Result<String, CoreError> {
    dyapp_p2p_net::debug_dns_probe(name_server.as_deref(), &hostname, &expected, &literal)
        .map_err(|error| CoreError::Failed(error.to_string()))
}
