//! Native smoke window synchronization. Signals follow completed OS operations/events.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::Manager;
use tokio::sync::watch;

use crate::window::Rect;

#[derive(Clone, Copy, Default)]
struct Snapshot {
    visible: Option<bool>,
    bounds: Option<Rect>,
}

pub(crate) struct Signals(watch::Sender<Snapshot>);

impl Default for Signals {
    fn default() -> Self {
        Self(watch::channel(Snapshot::default()).0)
    }
}

fn bounds(window: &tauri::Window) -> Result<Rect, String> {
    let at = window.outer_position().map_err(|error| error.to_string())?;
    let size = window.inner_size().map_err(|error| error.to_string())?;
    Ok(Rect {
        x: at.x,
        y: at.y,
        width: size.width,
        height: size.height,
    })
}

pub(crate) fn check_capture_bounds(
    window: &tauri::Window,
    name: &str,
    size: tauri::PhysicalSize<u32>,
) -> Result<(), String> {
    let actual = bounds(window)?;
    if actual.width == size.width && actual.height == size.height && actual.x == 0 && actual.y == 0
    {
        return Ok(());
    }
    Err(format!(
        "screenshot {name}: expected {size:?} at root origin, got {actual:?}"
    ))
}

#[cfg(target_os = "linux")]
pub(crate) async fn capture_webview(
    window: &tauri::Window,
    size: tauri::PhysicalSize<u32>,
) -> Result<Vec<u8>, String> {
    use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt};

    let webview = window
        .get_webview_window(window.label())
        .ok_or("screenshot webview is unavailable")?;
    let (complete, result) = tokio::sync::oneshot::channel();
    webview
        .with_webview(move |handle| {
            handle.inner().snapshot(
                SnapshotRegion::Visible,
                SnapshotOptions::NONE,
                None::<&webkit2gtk::gio::Cancellable>,
                move |surface| {
                    let png = surface
                        .map_err(|error| error.to_string())
                        .and_then(|surface| snapshot_png(&surface));
                    let _ = complete.send(png);
                },
            );
        })
        .map_err(|error| error.to_string())?;
    let bytes = tokio::time::timeout(Duration::from_secs(20), result)
        .await
        .map_err(|_| "webview snapshot timed out")?
        .map_err(|error| error.to_string())??;
    let decoder = image::codecs::png::PngDecoder::new(std::io::Cursor::new(&bytes))
        .map_err(|error| error.to_string())?;
    let dimensions = image::ImageDecoder::dimensions(&decoder);
    if dimensions != (size.width, size.height) {
        return Err(format!(
            "webview snapshot expected {size:?}, got {dimensions:?}"
        ));
    }
    Ok(bytes)
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn native_pixels(bytes: &[u8], points: &[[u32; 2]]) -> Result<Vec<[u8; 4]>, String> {
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?
        .to_rgba8();
    points
        .iter()
        .map(|&[x, y]| {
            if x >= image.width() || y >= image.height() {
                return Err(format!(
                    "pixel ({x}, {y}) is outside the {}x{} WebView snapshot",
                    image.width(),
                    image.height()
                ));
            }
            Ok(image.get_pixel(x, y).0)
        })
        .collect()
}

/// Sample the same native Linux `WebView` surface used for retained screenshots.
#[tauri::command]
pub(crate) async fn ui_test_pixels(
    window: tauri::Window,
    points: Vec<[u32; 2]>,
) -> Result<Vec<[u8; 4]>, String> {
    if std::env::var_os("DYAPP_UI_SHOTS").is_none() {
        return Ok(Vec::new());
    }
    ensure_test()?;
    if points.is_empty() || points.len() > 16 {
        return Err("native pixel sampling expects between 1 and 16 points".into());
    }
    #[cfg(target_os = "linux")]
    {
        let size = window.inner_size().map_err(|error| error.to_string())?;
        check_capture_bounds(&window, "pixels", size)?;
        let bytes = capture_webview(&window, size).await?;
        native_pixels(&bytes, &points)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (window, points);
        Ok(Vec::new())
    }
}

#[cfg(target_os = "linux")]
fn snapshot_png(surface: &cairo::Surface) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    surface
        .write_to_png(&mut bytes)
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

pub(crate) fn publish(window: &tauri::Window) {
    let visible = window.is_visible().ok();
    if let Some(signals) = window.try_state::<Signals>() {
        signals.0.send_modify(|state| {
            state.visible = visible;
        });
    }
}

pub(crate) fn geometry(window: &tauri::Window) {
    if let Some(signals) = window.try_state::<Signals>() {
        signals.0.send_replace(Snapshot {
            visible: window.is_visible().ok(),
            bounds: bounds(window).ok(),
        });
    }
}

async fn wait(
    changes: &mut watch::Receiver<Snapshot>,
    ready: impl FnMut(&Snapshot) -> bool + Send,
    phase: &'static str,
) -> Result<(), String> {
    tokio::time::timeout(Duration::from_secs(20), changes.wait_for(ready))
        .await
        .map_err(|_| format!("window readiness timed out: {phase}"))?
        .map(drop)
        .map_err(|error| error.to_string())
}

/// Hide/close, report native hidden readiness, then wait for an actual restore callback.
/// `restore: false` returns once hidden, which permits notices even if GTK retains active state;
/// `ui_test_restored` then waits for the restore.
#[tauri::command]
pub(crate) async fn ui_test_hide(
    app: tauri::AppHandle,
    window: tauri::Window,
    close: bool,
    restore: Option<bool>,
) -> Result<(), String> {
    ensure_test()?;
    let mut changes = window.state::<Signals>().0.subscribe();
    if close { window.close() } else { window.hide() }.map_err(|error| error.to_string())?;
    publish(&window);
    wait(&mut changes, |state| state.visible == Some(false), "hide").await?;
    marker(&app, "hidden")?;
    if restore == Some(false) {
        return Ok(());
    }
    // A new deadline starts after hiding completed, rather than sharing a startup timer.
    wait(&mut changes, |state| state.visible == Some(true), "restore").await
}

/// Request native focus; the webview waits for its actual document focus event.
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri injects an owned command window"
)]
#[tauri::command]
pub(crate) fn ui_test_focus(window: tauri::Window) -> Result<(), String> {
    ensure_test()?;
    window.set_focus().map_err(|error| error.to_string())
}

/// Send an allowlisted keystroke through the native input path.
#[cfg(any(target_os = "linux", target_os = "windows"))]
#[tauri::command]
pub(crate) async fn ui_test_key(key: String) -> Result<(), String> {
    ensure_test()?;
    let status = tauri::async_runtime::spawn_blocking(move || native_key(&key))
        .await
        .map_err(|error| error.to_string())??;
    if !status.success() {
        return Err(format!("native smoke key failed: {status}"));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn native_key(key: &str) -> Result<std::process::ExitStatus, String> {
    let code = match key {
        "Tab" | "Return" => key,
        "Space" => "space",
        "Paste" => "ctrl+v",
        _ => return Err("unsupported smoke key".into()),
    };
    std::process::Command::new("xdotool")
        .args(["key", "--clearmodifiers", code])
        .status()
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "windows")]
fn native_key(key: &str) -> Result<std::process::ExitStatus, String> {
    use std::os::windows::process::CommandExt;

    let keys = match key {
        "Tab" => "{TAB}",
        "Return" => "{ENTER}",
        "Space" => " ",
        "Paste" => "^v",
        _ => return Err("unsupported smoke key".into()),
    };
    let command = format!(
        "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.SendKeys]::SendWait('{keys}')"
    );
    std::process::Command::new("powershell.exe")
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW: retain focus in the webview.
        .args(["-NoProfile", "-NonInteractive", "-Command", &command])
        .status()
        .map_err(|error| error.to_string())
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
#[tauri::command]
pub(crate) async fn ui_test_paste_fixture(app: tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;

    ensure_test()?;
    tauri::async_runtime::spawn_blocking(move || {
        app.clipboard()
            .write_secret("dyapp-link:1:code".to_owned())
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(target_os = "windows")]
#[tauri::command]
pub(crate) async fn ui_test_forced_colors(enable: bool) -> Result<Option<bool>, String> {
    use std::os::windows::process::CommandExt;

    ensure_test()?;
    if std::env::var("RUNNER_ENVIRONMENT").as_deref() != Ok("github-hosted") {
        return Ok(None);
    }
    let script = include_str!("forced-colors.ps1");
    let mode = if enable { "enable" } else { "restore" };
    let command = format!("& {{\n{script}\n}} -Mode {mode}");
    let result = tauri::async_runtime::spawn_blocking(move || {
        std::process::Command::new("powershell.exe")
            .creation_flags(0x0800_0000)
            .args(["-NoProfile", "-NonInteractive", "-Command", &command])
            .output()
    })
    .await
    .map_err(|error| error.to_string())?
    .map_err(|error| error.to_string())?;
    if !result.status.success() {
        return Err(String::from_utf8_lossy(&result.stderr).into_owned());
    }
    match String::from_utf8_lossy(&result.stdout).trim() {
        "True" => Ok(Some(true)),
        "False" => Ok(Some(false)),
        _ => Err("Invalid Windows contrast state".into()),
    }
}

#[cfg(target_os = "linux")]
async fn registered_tray_item(bus: &zbus::Connection) -> Result<String, zbus::Error> {
    use zbus::export::futures_core::Stream;
    use zbus::proxy::{Builder, CacheProperties};

    let watcher = Builder::<zbus::Proxy<'_>>::new(bus)
        .destination("org.kde.StatusNotifierWatcher")
        .path("/StatusNotifierWatcher")
        .interface("org.kde.StatusNotifierWatcher")
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let mut registrations = watcher
        .receive_signal("StatusNotifierItemRegistered")
        .await?;
    loop {
        let items: Vec<String> = watcher
            .get_property("RegisteredStatusNotifierItems")
            .await?;
        match items.as_slice() {
            [item] => return Ok(item.clone()),
            [] => {
                std::future::poll_fn(|cx| std::pin::Pin::new(&mut registrations).poll_next(cx))
                    .await
                    .ok_or_else(|| zbus::Error::Failure("tray watcher disconnected".into()))?;
            }
            _ => {
                return Err(zbus::Error::Failure(format!(
                    "expected one tray item: {items:?}"
                )))
            }
        }
    }
}

#[cfg(target_os = "linux")]
async fn wait_for_tray_status(
    bus: &zbus::Connection,
    item: &str,
    expected: &str,
) -> Result<(), zbus::Error> {
    use zbus::export::futures_core::Stream;
    use zbus::proxy::{Builder, CacheProperties};

    let (service, path) = item
        .split_once('/')
        .ok_or_else(|| zbus::Error::Failure(format!("invalid registered tray item: {item}")))?;
    let path = format!("/{path}");
    let icon = Builder::<zbus::Proxy<'_>>::new(bus)
        .destination(service)
        .path(path.as_str())
        .interface("org.kde.StatusNotifierItem")
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let mut changes = icon.receive_signal("NewStatus").await?;
    // Subscribe before reading: a transition can complete either side of the IPC response.
    loop {
        let status: String = icon.get_property("Status").await?;
        if status == expected {
            return Ok(());
        }
        std::future::poll_fn(|cx| std::pin::Pin::new(&mut changes).poll_next(cx))
            .await
            .ok_or_else(|| zbus::Error::Failure("tray item disconnected".into()))?;
    }
}

#[cfg(target_os = "linux")]
#[tauri::command]
pub(crate) async fn ui_test_tray_status(expected: String) -> Result<String, String> {
    ensure_test()?;
    if !matches!(expected.as_str(), "Active" | "Passive") {
        return Err("unsupported tray status".into());
    }
    tokio::time::timeout(Duration::from_secs(20), async {
        let bus = zbus::Connection::session().await?;
        let item = registered_tray_item(&bus).await?;
        wait_for_tray_status(&bus, &item, &expected).await?;
        Ok::<_, zbus::Error>(item)
    })
    .await
    .map_err(|_| format!("tray host did not report {expected} before deadline"))?
    .map_err(|error| error.to_string())
}

/// Waits until the window is visible; the watch keeps the last state, so an earlier restore counts.
#[tauri::command]
pub(crate) async fn ui_test_restored(window: tauri::Window) -> Result<(), String> {
    ensure_test()?;
    let mut changes = window.state::<Signals>().0.subscribe();
    wait(&mut changes, |state| state.visible == Some(true), "restore").await
}

#[derive(Serialize, Deserialize)]
struct Expected {
    normal: Rect,
    displays: Vec<Rect>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Environment {
    min_size: [u32; 2],
    expected: Option<Rect>,
    #[cfg(target_os = "macos")]
    work_area: Rect,
    #[cfg(target_os = "macos")]
    frame_insets: [u32; 2],
}

pub(crate) fn marker(app: &tauri::AppHandle, name: &str) -> Result<(), String> {
    ensure_test()?;
    if name.is_empty()
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return Err("invalid readiness marker".into());
    }
    let root = crate::config_dir(app)?;
    let temp = root.join(format!("{name}.tmp"));
    std::fs::write(&temp, std::process::id().to_string())
        .and_then(|()| std::fs::rename(temp, root.join(name)))
        .map_err(|error| error.to_string())
}

/// Emit a structured marker with only fixed test-operation labels.
#[tauri::command]
pub(crate) async fn ui_test_transition(operation: String, phase: String) -> Result<(), String> {
    ensure_test()?;
    if !matches!(
        operation.as_str(),
        "sticker-import"
            | "sticker-reopen"
            | "sticker-peer-fetch"
            | "flood-accept"
            | "flood-receive"
            | "device-code-document-focus"
            | "device-code-clipboard-seed"
            | "device-code-blocked-paste"
            | "device-code-after-blocked-paste"
            | "device-code-paste"
            | "device-code-trusted-input"
            | "device-code-force-colors-enable"
            | "device-code-forced-colors-active"
            | "device-code-contrast-document-focus"
            | "device-code-contrast-tab"
            | "device-code-forced-colors-focus"
            | "device-code-force-colors-restore"
            | "device-code-dialog-close"
    ) || !matches!(phase.as_str(), "start" | "done" | "error")
    {
        return Err("unsupported smoke transition".into());
    }
    println!("UI_SMOKE_TRANSITION:{operation}:{phase}");
    Ok(())
}

pub(crate) fn ensure_test() -> Result<(), String> {
    if std::env::args().any(|arg| arg == "--ui-test")
        && std::env::var_os("DYAPP_TEST_CONFIG_DIR").is_some()
    {
        Ok(())
    } else {
        Err("UI test only".into())
    }
}

fn display(monitor: &tauri::Monitor) -> Rect {
    Rect {
        x: monitor.position().x,
        y: monitor.position().y,
        width: monitor.size().width,
        height: monitor.size().height,
    }
}

fn expected(window: &tauri::Window) -> Result<Option<Expected>, String> {
    let path = crate::config_dir(window.app_handle())?.join("expected-window.json");
    match std::fs::read(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| error.to_string()),
    }
}

fn environment(window: &tauri::Window) -> Result<Environment, String> {
    let config = window.app_handle().config();
    let configured = config
        .app
        .windows
        .iter()
        .find(|item| item.label == window.label())
        .ok_or("no window configuration")?;
    let scale = window.scale_factor().map_err(|error| error.to_string())?;
    let minimum: tauri::PhysicalSize<u32> = tauri::LogicalSize::new(
        configured.min_width.unwrap_or(1.0),
        configured.min_height.unwrap_or(1.0),
    )
    .to_physical(scale);
    #[cfg(target_os = "macos")]
    let (work_area, frame_insets) = {
        let monitor = window
            .current_monitor()
            .map_err(|error| error.to_string())?
            .ok_or("no current display")?;
        let area = monitor.work_area();
        let inner = window.inner_size().map_err(|error| error.to_string())?;
        let outer = window.outer_size().map_err(|error| error.to_string())?;
        (
            Rect {
                x: area.position.x,
                y: area.position.y,
                width: area.size.width,
                height: area.size.height,
            },
            [
                outer.width.saturating_sub(inner.width),
                outer.height.saturating_sub(inner.height),
            ],
        )
    };
    Ok(Environment {
        min_size: [minimum.width, minimum.height],
        expected: expected(window)?.map(|value| value.normal),
        #[cfg(target_os = "macos")]
        work_area,
        #[cfg(target_os = "macos")]
        frame_insets,
    })
}

async fn resize(window: &tauri::Window, at: Rect) -> Result<(), String> {
    let mut changes = window.state::<Signals>().0.subscribe();
    geometry(window);
    window
        .set_size(tauri::PhysicalSize::new(at.width, at.height))
        .map_err(|error| error.to_string())?;
    wait(
        &mut changes,
        |state| {
            state
                .bounds
                .is_some_and(|value| value.width == at.width && value.height == at.height)
        },
        "resize",
    )
    .await
    .map_err(|error| {
        format!(
            "{error}; requested {at:?}, native bounds {:?}",
            bounds(window)
        )
    })?;
    window
        .set_position(tauri::PhysicalPosition::new(at.x, at.y))
        .map_err(|error| error.to_string())?;
    wait(
        &mut changes,
        |state| {
            state
                .bounds
                .is_some_and(|value| value.x == at.x && value.y == at.y)
        },
        "move",
    )
    .await
}

/// Bounds are physical pixels; constraints come from the actual configuration and display scale.
#[tauri::command]
pub(crate) async fn ui_test_window(
    window: tauri::Window,
    set: Option<Rect>,
    remember: Option<bool>,
) -> Result<(Rect, Rect, Environment), String> {
    ensure_test()?;
    if let Some(at) = set {
        resize(&window, at).await?;
        if remember == Some(true) {
            let displays = window
                .available_monitors()
                .map_err(|error| error.to_string())?
                .iter()
                .map(display)
                .collect();
            let fixture = Expected {
                normal: at,
                displays,
            };
            let path = crate::config_dir(window.app_handle())?.join("expected-window.json");
            std::fs::write(
                path,
                serde_json::to_vec(&fixture).map_err(|error| error.to_string())?,
            )
            .map_err(|error| error.to_string())?;
        }
    }
    let primary = window
        .primary_monitor()
        .map_err(|error| error.to_string())?
        .ok_or("no primary display")?;
    Ok((bounds(&window)?, display(&primary), environment(&window)?))
}
