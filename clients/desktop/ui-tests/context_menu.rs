//! Drive the real GTK selection menu and clipboard under the Linux smoke display.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gtk::prelude::*;
use tokio::sync::oneshot;
use webkit2gtk::WebViewExt;

#[tauri::command]
pub(crate) async fn ui_test_text_menu(
    window: tauri::WebviewWindow,
    x: u32,
    y: u32,
) -> Result<String, String> {
    crate::ui_smoke::window::ensure_test()?;
    let (armed, ready) = oneshot::channel();
    let (complete, copied) = oneshot::channel();
    window
        .with_webview(move |platform| {
            let view = platform.inner();
            let complete = RefCell::new(Some(complete));
            view.connect_context_menu(move |view, _, _, _| {
                if let Some(complete) = complete.borrow_mut().take() {
                    let view = view.clone();
                    gtk::glib::idle_add_local_once(move || check_menu(&view, complete));
                }
                false
            });
            let _ = armed.send(());
        })
        .map_err(|error| error.to_string())?;
    tokio::time::timeout(Duration::from_secs(10), ready)
        .await
        .map_err(|_| "GTK menu observer did not start")?
        .map_err(|error| error.to_string())?;
    click(&window, x, y).await?;
    tokio::time::timeout(Duration::from_secs(10), copied)
        .await
        .map_err(|_| "GTK menu or clipboard did not complete")?
        .map_err(|error| error.to_string())?
}

async fn click(window: &tauri::WebviewWindow, x: u32, y: u32) -> Result<(), String> {
    let origin = window.inner_position().map_err(|error| error.to_string())?;
    let x = (i64::from(origin.x) + i64::from(x)).to_string();
    let y = (i64::from(origin.y) + i64::from(y)).to_string();
    let status = tauri::async_runtime::spawn_blocking(move || {
        std::process::Command::new("xdotool")
            .args(["mousemove", &x, &y, "click", "3"])
            .status()
    })
    .await
    .map_err(|error| error.to_string())?
    .map_err(|error| error.to_string())?;
    if !status.success() {
        return Err(format!("xdotool click failed: {status}"));
    }
    Ok(())
}

fn check_menu(view: &webkit2gtk::WebView, complete: oneshot::Sender<Result<String, String>>) {
    let Some(copy) = copy_item(view) else {
        let _ = complete.send(Err("Native selection menu has unexpected labels".into()));
        return;
    };
    let clipboard = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
    let complete = RefCell::new(Some(complete));
    let handler = Rc::new(RefCell::new(None));
    let registered = Rc::clone(&handler);
    *handler.borrow_mut() = Some(
        clipboard.connect_local("owner-change", false, move |values| {
            let clipboard = values.first()?.get::<gtk::Clipboard>().ok()?;
            if let Some(id) = registered.borrow_mut().take() {
                clipboard.disconnect(id);
            }
            if let Some(complete) = complete.borrow_mut().take() {
                clipboard.request_text(move |_, text| {
                    let _ = complete.send(
                        text.map(str::to_owned)
                            .ok_or_else(|| "Native Copy returned no text".into()),
                    );
                });
            }
            None
        }),
    );
    if let Some(menu) = copy.parent().and_downcast::<gtk::MenuShell>() {
        menu.activate_item(&copy, true);
    }
}

fn copy_item(view: &webkit2gtk::WebView) -> Option<gtk::MenuItem> {
    let russian = crate::ui_test_russian();
    let (copy, highlight) = if russian {
        ("Копировать", "Копировать ссылку с выделением")
    } else {
        ("Copy", "Copy Link with Highlight")
    };
    let items: Vec<_> = crate::context_menu::popup_items(view).collect();
    if !items.iter().any(|item| {
        item.label()
            .is_some_and(|label| label.as_str() == highlight)
    }) {
        return None;
    }
    items.into_iter().find(|item| {
        item.label()
            .is_some_and(|label| label.trim_start_matches('_') == copy)
    })
}
