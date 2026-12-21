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
    let Some((copy, highlight)) = selection_items(view) else {
        let _ = complete.send(Err("Native selection menu has unexpected labels".into()));
        return;
    };
    let Some(clock) = highlight.frame_clock() else {
        let _ = complete.send(Err("Native selection menu has no frame clock".into()));
        return;
    };
    let repaint = highlight.clone();
    let pending = RefCell::new(Some((copy, complete)));
    let handler = Rc::new(RefCell::new(None));
    let registered = Rc::clone(&handler);
    *handler.borrow_mut() = Some(clock.connect_after_paint(move |clock| {
        if let Some(id) = registered.borrow_mut().take() {
            clock.disconnect(id);
        }
        let Some((copy, complete)) = pending.borrow_mut().take() else {
            return;
        };
        if let Err(error) = check_label_fit(&highlight) {
            let _ = complete.send(Err(error));
        } else {
            gtk::glib::idle_add_local_once(move || activate_copy(&copy, complete));
        }
    }));
    repaint.queue_draw();
}

fn activate_copy(copy: &gtk::MenuItem, complete: oneshot::Sender<Result<String, String>>) {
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
        menu.activate_item(copy, true);
    }
}

fn selection_items(view: &webkit2gtk::WebView) -> Option<(gtk::MenuItem, gtk::MenuItem)> {
    let russian = crate::ui_test_russian();
    let (copy, highlight) = if russian {
        ("Копировать", "Копировать ссылку с выделением")
    } else {
        ("Copy", "Copy Link with Highlight")
    };
    let items: Vec<_> = crate::context_menu::popup_items(view).collect();
    let highlight = items
        .iter()
        .find(|item| {
            item.label()
                .is_some_and(|label| label.as_str() == highlight)
        })?
        .clone();
    let copy = items.into_iter().find(|item| {
        item.label()
            .is_some_and(|label| label.trim_start_matches('_') == copy)
    })?;
    Some((copy, highlight))
}

fn check_label_fit(item: &gtk::MenuItem) -> Result<(), String> {
    let label = item
        .child()
        .and_downcast::<gtk::Label>()
        .ok_or("Selection menu row has no GTK label")?;
    let layout = label
        .layout()
        .ok_or("Selection label has no Pango layout")?;
    let draw_window = label.window().ok_or("Selection label is not realized")?;
    let popup = item
        .parent()
        .and_downcast::<gtk::Menu>()
        .and_then(|menu| menu.window())
        .ok_or("Selection label has no popup window")?;
    let monitor = popup
        .display()
        .monitor_at_window(&popup)
        .ok_or("Selection popup has no monitor")?;
    let workarea = monitor.workarea();
    let (_, draw_x, _) = draw_window.origin();
    let (_, popup_x, _) = popup.origin();
    let (layout_x, _) = label.layout_offsets();
    let (ink, _) = layout.pixel_extents();
    let ink_left = draw_x + layout_x + ink.x();
    let ink_right = ink_left + ink.width();
    let visible_left = popup_x.max(workarea.x());
    let visible_right = (popup_x + popup.width()).min(workarea.x() + workarea.width());
    let fits = |right| {
        !layout.is_ellipsized()
            && ink_left < ink_right
            && ink_left >= visible_left
            && ink_right <= right
    };
    if !fits(visible_right) {
        return Err(format!(
            "Selection label clipped: ink {ink_left}..{ink_right}, visible {visible_left}..{visible_right}, ellipsized={}",
            layout.is_ellipsized(),
        ));
    }
    if fits(ink_right - 1) {
        return Err("Selection label fit check accepted a clipped boundary".into());
    }
    Ok(())
}
