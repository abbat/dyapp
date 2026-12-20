//! Run `UniFFI`'s binding-generator CLI for the compiled native interface.

#[cfg(all(not(target_os = "android"), not(test)))]
fn main() {
    uniffi::uniffi_bindgen_main();
}

#[cfg(any(target_os = "android", test))]
fn main() -> std::process::ExitCode {
    eprintln!("UniFFI binding generation requires a host build.");
    std::process::ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    #[test]
    fn android_fallback_exits_with_failure() {
        assert_eq!(super::main(), std::process::ExitCode::FAILURE);
    }
}
