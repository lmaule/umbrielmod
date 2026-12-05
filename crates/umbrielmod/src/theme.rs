//! Following the Noctalia colour scheme.
//!
//! Noctalia's GTK 4 template writes libadwaita colours to
//! `~/.config/gtk-4.0/noctalia.css`. GTK reads its `gtk.css` only at
//! startup, so this loads that file into the app directly and reloads it
//! whenever Noctalia rewrites it: a new palette or wallpaper recolours the
//! app straight away. Dark and light follow the system through libadwaita.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;

use gtk::gio;
use gtk::prelude::*;

pub struct NoctaliaTheme {
    provider: gtk::CssProvider,
    monitor: RefCell<Option<gio::FileMonitor>>,
    enabled: Cell<bool>,
}

impl NoctaliaTheme {
    pub fn new() -> Self {
        Self {
            provider: gtk::CssProvider::new(),
            monitor: RefCell::new(None),
            enabled: Cell::new(false),
        }
    }

    pub fn css_path() -> Option<PathBuf> {
        umbriel_config::paths::config_home().map(|c| c.join("gtk-4.0/noctalia.css"))
    }

    pub fn set_enabled(&self, on: bool) {
        let Some(display) = gtk::gdk::Display::default() else {
            return;
        };
        if on == self.enabled.get() {
            return;
        }
        self.enabled.set(on);
        if !on {
            gtk::style_context_remove_provider_for_display(&display, &self.provider);
            self.monitor.replace(None);
            return;
        }
        let Some(path) = Self::css_path() else { return };
        self.load(&path);
        gtk::style_context_add_provider_for_display(
            &display,
            &self.provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        // Watch for Noctalia rewriting the palette, including the first time.
        let file = gio::File::for_path(&path);
        if let Ok(monitor) = file.monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE) {
            let provider = self.provider.clone();
            monitor.connect_changed(move |_, _, _, event| {
                use gio::FileMonitorEvent as E;
                if matches!(
                    event,
                    E::ChangesDoneHint | E::Created | E::MovedIn | E::Renamed | E::Deleted
                ) {
                    load_into(&provider, &path);
                }
            });
            self.monitor.replace(Some(monitor));
        }
    }

    fn load(&self, path: &std::path::Path) {
        load_into(&self.provider, path);
    }
}

fn load_into(provider: &gtk::CssProvider, path: &std::path::Path) {
    if path.is_file() {
        provider.load_from_path(path);
    } else {
        provider.load_from_string("");
    }
}
