//! The tray icon with Open and Quit, and the Settings that control it (v0.0.1-client-screens.md,
//! Desktop window and tray). On Linux a tray exists only while a `StatusNotifierItem` host is on the
//! session bus; when it goes away the window is shown again, so the app never stays unreachable.

/// Settings → Window: the tray icon and close-to-tray, stored when `prefs` is given.
/// The localized labels cover menu actions and notifications.
#[tauri::command]
pub(crate) async fn set_tray(
    app: tauri::AppHandle,
    prefs: Option<Prefs>,
    labels: [String; 4],
) -> Result<State, &'static str> {
    validate_labels(&labels)?;
    let config = crate::config_dir(&app).ok();
    Ok(set(&app, config.as_deref(), prefs, labels))
}

/// Ctrl+Q: ends the process; the window state is saved on the way out.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command state and request values by value"
)]
pub(crate) fn quit(app: tauri::AppHandle) {
    #[cfg(feature = "ui-smoke")]
    if std::env::args().any(|arg| arg == "--ui-test") {
        if matches!(crate::ui_test_step().as_str(), "window:save" | "tray:quit") {
            println!("UI_SMOKE_PASS:");
        } else {
            println!("UI_SMOKE_FAIL: unexpected Quit");
            app.exit(1);
            return;
        }
    }
    app.exit(0);
}

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub struct Prefs {
    pub show: bool,
    pub close_to_tray: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            show: true,
            close_to_tray: false,
        }
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub struct State {
    pub available: bool,
    pub show: bool,
    pub close_to_tray: bool,
}

#[derive(Default)]
struct Inner {
    prefs: Option<Prefs>,
    available: bool,
    /// Open, Quit, fixed notice and Sticker in the UI language; the icon waits for them.
    labels: Option<[String; 4]>,
    shown: bool,
    #[cfg(target_os = "linux")]
    menu_items: Option<[MenuItem<tauri::Wry>; 2]>,
}

/// `hides` mirrors the state for window events: the main thread must not wait on the lock while
/// the watcher holds it and waits on the main thread to build the icon.
#[derive(Default)]
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub struct Tray {
    inner: Mutex<Inner>,
    hides: AtomicBool,
}

const FILE: &str = "tray.json";
const ID: &str = "main";
#[cfg(target_os = "linux")]
const WATCHER: &str = "org.kde.StatusNotifierWatcher";

impl Tray {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Closing the window hides it only while the icon is there to bring it back.
    #[expect(unreachable_pub, reason = "Retained module API visibility")]
    pub fn hides_on_close(&self) -> bool {
        self.hides.load(Ordering::SeqCst)
    }
}

/// Settings → Window: loads the saved choice on first call, stores `prefs` when given, takes the
/// menu labels, then shows or removes the icon to match.
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub fn set(
    app: &AppHandle,
    config: Option<&Path>,
    prefs: Option<Prefs>,
    labels: [String; 4],
) -> State {
    let tray = app.state::<Tray>();
    let mut inner = tray.lock();
    inner.prefs.get_or_insert_with(|| {
        config
            .and_then(|dir| crate::file_store::read_settings(&dir.join(FILE)).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    });
    if let Some(prefs) = prefs {
        // Without the icon there is nothing to close to.
        let prefs = Prefs {
            close_to_tray: prefs.show && prefs.close_to_tray,
            ..prefs
        };
        if let (Some(dir), Ok(json)) = (config, serde_json::to_vec(&prefs)) {
            let _ = fs::create_dir_all(dir);
            let _ = fs::write(dir.join(FILE), json);
        }
        inner.prefs = Some(prefs);
    }
    let rebuild = inner.labels.as_ref() != Some(&labels);
    inner.labels = Some(labels);
    apply(app, &tray, &mut inner, rebuild);
    let prefs = inner.prefs.unwrap_or_default();
    State {
        available: inner.available,
        show: prefs.show,
        close_to_tray: prefs.close_to_tray,
    }
}

/// Shows the icon when the host, the labels and the setting allow it, and removes it otherwise.
fn apply(app: &AppHandle, tray: &Tray, inner: &mut Inner, rebuild: bool) {
    let wanted = inner.available && inner.prefs.is_some_and(|prefs| prefs.show);
    let labels = inner.labels.clone().filter(|_| wanted);
    #[cfg(target_os = "linux")]
    let result = update_linux_icon(app, inner, labels.as_ref(), rebuild);
    #[cfg(not(target_os = "linux"))]
    let result = update_rebuilt_icon(app, inner, labels, rebuild);
    if let Err(error) = result {
        inner.shown = false;
        eprintln!("Could not update tray icon: {error}");
    }
    let close = inner.prefs.is_some_and(|prefs| prefs.close_to_tray);
    tray.hides.store(inner.shown && close, Ordering::SeqCst);
    #[cfg(all(feature = "ui-smoke", target_os = "macos"))]
    if inner.shown {
        let _ = crate::ui_smoke::window::marker(app, "tray-ready");
    }
    #[cfg(target_os = "macos")]
    if !inner.shown || !close {
        crate::macos::restore_dock(app);
    }
}

#[cfg(target_os = "linux")]
fn update_linux_icon(
    app: &AppHandle,
    inner: &mut Inner,
    labels: Option<&[String; 4]>,
    refresh_labels: bool,
) -> tauri::Result<()> {
    // Ayatana can keep the first D-Bus object exported after the Rust icon is dropped.
    if let Some(icon) = app.tray_by_id(ID) {
        if let (true, Some([open, quit, _, _]), Some([open_item, quit_item])) =
            (refresh_labels || !inner.shown, labels, &inner.menu_items)
        {
            open_item.set_text(open)?;
            quit_item.set_text(quit)?;
        }
        icon.set_visible(labels.is_some())?;
        inner.shown = labels.is_some();
    } else if let Some([open, quit, _, _]) = labels {
        inner.menu_items = Some(build(app, open, quit)?);
        inner.shown = true;
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn update_rebuilt_icon(
    app: &AppHandle,
    inner: &mut Inner,
    labels: Option<[String; 4]>,
    rebuild: bool,
) -> tauri::Result<()> {
    if inner.shown && (rebuild || labels.is_none()) {
        app.remove_tray_by_id(ID);
        inner.shown = false;
    }
    if let (Some([open, quit, _, _]), false) = (labels, inner.shown) {
        build(app, &open, &quit)?;
        inner.shown = true;
    }
    Ok(())
}

fn menu_action(app: &AppHandle, action: &str) {
    #[cfg(all(feature = "ui-smoke", target_os = "macos"))]
    let _ = crate::ui_smoke::window::marker(app, &format!("tray-action-{action}"));
    match action {
        "open" => show(app),
        "quit" => self::quit(app.clone()),
        _ => {}
    }
}

fn build(app: &AppHandle, open: &str, quit: &str) -> tauri::Result<[MenuItem<tauri::Wry>; 2]> {
    let open = MenuItem::with_id(app, "open", open, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", quit, true, None::<&str>)?;
    let mut builder = TrayIconBuilder::with_id(ID)
        .tooltip("DYApp")
        .menu(&Menu::with_items(app, &[&open, &quit])?)
        .on_menu_event(|app, event| menu_action(app, event.id.as_ref()));
    // Without XDG_RUNTIME_DIR the default is /tmp/tray-icon, which another user may own.
    if let Ok(dir) = app.path().app_cache_dir() {
        builder = builder.temp_dir_path(dir.join("tray-icon"));
    }
    #[cfg(target_os = "macos")]
    {
        let bytes: Vec<u8> =
            serde_json::from_str(include_str!("../macos/icons/tray-template.json"))?;
        let image = image::load_from_memory(&bytes)
            .map_err(|error| {
                tauri::Error::InvalidIcon(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    error,
                ))
            })?
            .into_rgba8();
        let (width, height) = image.dimensions();
        builder = builder
            .icon(tauri::image::Image::new_owned(
                image.into_raw(),
                width,
                height,
            ))
            .icon_as_template(true);
    }
    #[cfg(not(target_os = "macos"))]
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok([open, quit])
}

const MAX_LABEL_BYTES: usize = 256;

/// Reject oversized menu and notice labels before updating tray preferences or native UI.
pub(crate) fn validate_labels(labels: &[String; 4]) -> Result<(), &'static str> {
    if labels.iter().any(|label| label.len() > MAX_LABEL_BYTES) {
        return Err("Tray label is too long");
    }
    Ok(())
}

/// Open, fixed notice and Sticker labels, once the page has given them.
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub fn notice_labels(app: &AppHandle) -> Option<(String, String, String)> {
    let tray = app.state::<Tray>();
    let inner = tray.lock();
    let labels = inner.labels.as_ref();
    labels.map(|[open, _, notice, sticker]| (open.clone(), notice.clone(), sticker.clone()))
}

#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub fn show(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    crate::macos::restore_dock(app);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        #[cfg(feature = "ui-smoke")]
        crate::ui_smoke::window::publish(&window.as_ref().window());
    }
}

/// A host appeared or went away; a window hidden to a vanished tray comes back.
fn available(app: &AppHandle, now: bool) {
    let tray = app.state::<Tray>();
    let mut inner = tray.lock();
    if inner.available == now {
        return;
    }
    inner.available = now;
    apply(app, &tray, &mut inner, false);
    drop(inner);
    if !now {
        show(app);
    }
}

/// The appindicator library the tray loads at run time; without it tray-icon panics.
#[cfg(target_os = "linux")]
fn library() -> bool {
    std::process::Command::new("/sbin/ldconfig")
        .arg("-p")
        .output()
        .is_ok_and(|out| {
            let text = String::from_utf8_lossy(&out.stdout);
            ["libayatana-appindicator3.so", "libappindicator3.so"]
                .iter()
                .any(|name| text.contains(name))
        })
}

/// Follows the `StatusNotifierItem` host on the session bus, checking every two seconds.
#[cfg(target_os = "linux")]
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub fn watch(app: AppHandle) {
    if !library() {
        return;
    }
    std::thread::spawn(move || {
        tauri::async_runtime::block_on(async move {
            let Ok(bus) = zbus::Connection::session().await else {
                return;
            };
            let Ok(dbus) = zbus::fdo::DBusProxy::new(&bus).await else {
                return;
            };
            let Ok(name) = zbus::names::BusName::try_from(WATCHER) else {
                return;
            };
            loop {
                available(
                    &app,
                    dbus.name_has_owner(name.clone()).await.unwrap_or(false),
                );
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
        });
    });
}

/// Windows always has a notification area.
#[cfg(target_os = "linux")]
const INSTANCE: &str = "com.dyapp.SingleInstance";
#[cfg(target_os = "linux")]
const INSTANCE_PATH: &str = "/com/dyapp/SingleInstance";

#[cfg(target_os = "linux")]
struct Instance(AppHandle);

#[cfg(target_os = "linux")]
#[zbus::interface(name = "com.dyapp.SingleInstance")]
impl Instance {
    fn show(&self) {
        show(&self.0);
    }
}

/// The first launch of a session owns a bus name; a later one has it show the window and exits.
/// Without a session bus every launch goes on. tauri-plugin-single-instance does the same on
/// zbus 5, whose retired crates stay out of this lockfile. A plugin hook, as the window must not
/// open first.
#[cfg(target_os = "linux")]
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub fn one_instance() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::<tauri::Wry>::new("single-instance")
        .setup(|app, _| {
            tauri::async_runtime::block_on(async {
                let served = zbus::connection::Builder::session()
                    .serve_at(INSTANCE_PATH, Instance(app.clone()))
                    .build()
                    .await;
                let Ok(bus) = served else { return };
                // The default flags would take the name away from the first launch.
                let only = zbus::fdo::RequestNameFlags::DO_NOT_QUEUE;
                match bus.request_name_with_flags(INSTANCE, only).await {
                    Ok(_) => {
                        app.manage(bus);
                    }
                    Err(zbus::Error::NameTaken) => {
                        let path = Some(INSTANCE);
                        let _ = bus
                            .call_method(path, INSTANCE_PATH, path, "Show", &())
                            .await;
                        std::process::exit(0);
                    }
                    Err(_) => {}
                }
            });
            Ok(())
        })
        .build()
}

#[cfg(all(feature = "ui-smoke", target_os = "macos"))]
fn forwarded_test_action(app: &AppHandle, args: &[String]) -> bool {
    if !std::env::args().any(|arg| arg == "--ui-test") {
        return false;
    }
    let action = args
        .iter()
        .find_map(|arg| arg.strip_prefix("--ui-test-tray-action="));
    if let Some(action @ ("open" | "quit")) = action {
        menu_action(app, action);
        return true;
    }
    false
}

#[cfg(not(target_os = "linux"))]
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub fn one_instance() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    #[cfg(feature = "ui-smoke")]
    if std::env::args().any(|arg| arg == "--ui-test")
        && ["peer:sticker-answer:", "link-wait:"]
            .iter()
            .any(|prefix| crate::ui_test_step().starts_with(prefix))
    {
        return tauri::plugin::Builder::<tauri::Wry>::new("isolated-smoke-peer").build();
    }
    tauri_plugin_single_instance::init(|app, args, _| {
        #[cfg(all(feature = "ui-smoke", target_os = "macos"))]
        if forwarded_test_action(app, &args) {
            return;
        }
        drop(args);
        show(app);
    })
}

#[cfg(not(target_os = "linux"))]
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub fn watch(app: AppHandle) {
    available(&app, true);
}

#[cfg(test)]
mod tests {
    use super::{validate_labels, MAX_LABEL_BYTES};

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_window_and_tray_icon_has_no_backdrop() {
        let icon = image::load_from_memory(include_bytes!("../linux/icons/icon.png"))
            .expect("Linux icon must decode")
            .to_rgba8();
        let (width, height) = icon.dimensions();
        assert_eq!((width, height), (32, 32));
        assert!(icon.get_pixel(width / 2, height / 2)[3] > 0);
        for (x, y) in [
            (width / 2, 0),
            (0, height / 2),
            (width - 1, height / 2),
            (width / 2, height - 1),
        ] {
            assert_eq!(icon.get_pixel(x, y)[3], 0);
        }
    }

    #[test]
    fn tray_labels_are_bounded_by_utf8_bytes() {
        let labels = [
            "Open".into(),
            "Quit".into(),
            "New message".into(),
            "Ж".repeat(MAX_LABEL_BYTES / 2),
        ];
        assert!(validate_labels(&labels).is_ok());
        for index in 0..labels.len() {
            let mut oversized = labels.clone();
            oversized[index] = "Ж".repeat(MAX_LABEL_BYTES / 2);
            oversized[index].push('x');
            assert!(validate_labels(&oversized).is_err());
        }
    }
}
