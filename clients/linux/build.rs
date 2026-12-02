include!("../desktop/ipc_acl_build.rs");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tauri_build::try_build(desktop_acl()?).map_err(|error| error.to_string().into())
}
