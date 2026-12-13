include!("../desktop/ipc_acl_build.rs");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("PROFILE").as_deref() == Ok("release") {
        println!("cargo:rustc-link-arg-bin=dyapp-macos=-Wl,-reproducible");
    }
    tauri_build::try_build(desktop_acl()?).map_err(|error| error.to_string().into())
}
