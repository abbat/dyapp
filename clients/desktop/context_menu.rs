//! Localize the selection popup while preserving `WebKitGTK` clipboard actions.

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use gtk::{glib, prelude::*};
use webkit2gtk::{HitTestResultExt, WebViewExt};

#[derive(Clone, Default)]
pub(crate) struct Language(Arc<AtomicBool>);

impl Language {
    pub(crate) fn set_russian(&self, russian: bool) {
        self.0.store(russian, Ordering::Relaxed);
    }
}

pub(crate) fn attach(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    use tauri::Manager;

    let language = window.state::<Language>().inner().clone();
    window.with_webview(move |platform| install(&platform.inner(), language))
}

fn install(view: &webkit2gtk::WebView, language: Language) {
    view.connect_context_menu(move |view, _, _, hit| {
        if hit.context_is_selection() {
            let russian = language.0.load(Ordering::Relaxed);
            let view = view.downgrade();
            // WebKit attaches and maps its GtkMenu after this signal returns.
            glib::idle_add_local_once(move || {
                if let Some(view) = view.upgrade() {
                    relabel_popup(&view, russian);
                }
            });
        }
        false
    });
}

fn relabel_popup(view: &webkit2gtk::WebView, russian: bool) {
    let labels = [
        ("_Copy", "_Копировать"),
        ("Copy", "Копировать"),
        ("Copy Link with Highlight", "Копировать ссылку с выделением"),
    ];
    // The host may already have translated WebKit's labels using its own locale.
    let translations = labels.map(|(english, translated)| {
        (
            english,
            translated,
            glib::dgettext(Some("WebKitGTK-4.1"), english),
        )
    });
    for menu in popup_menus(view) {
        let mut changed = false;
        for item in menu_items(&menu) {
            let Some(label) = item.label() else { continue };
            let Some((english, translated, _)) =
                translations.iter().find(|(english, _, system)| {
                    label.as_str() == *english || label.as_str() == system.as_str()
                })
            else {
                continue;
            };
            let replacement = if russian { translated } else { english };
            if label.as_str() != *replacement {
                item.set_label(replacement);
                changed = true;
            }
        }
        if changed {
            // GTK positioned the popup using the old label widths. Recompute its size
            // and placement at the original anchor after updating all of its items.
            menu.reposition();
        }
    }
}

fn popup_menus(view: &webkit2gtk::WebView) -> impl Iterator<Item = gtk::Menu> {
    gtk::Menu::for_attach_widget(view)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk::Menu>().ok())
        .filter(WidgetExt::is_mapped)
}

fn menu_items(menu: &gtk::Menu) -> impl Iterator<Item = gtk::MenuItem> {
    menu.children()
        .into_iter()
        .filter_map(|item| item.downcast::<gtk::MenuItem>().ok())
}

#[cfg(feature = "ui-smoke")]
pub(super) fn popup_items(view: &webkit2gtk::WebView) -> impl Iterator<Item = gtk::MenuItem> {
    popup_menus(view).flat_map(|menu| menu_items(&menu))
}
