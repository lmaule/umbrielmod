//! Following the Noctalia colour scheme.
//!
//! Noctalia's GTK 4 template writes libadwaita colours to
//! `~/.config/gtk-4.0/noctalia.css`. GTK reads its `gtk.css` only at
//! startup, so this loads that file into the app directly and reloads it
//! whenever Noctalia rewrites it: a new palette or wallpaper recolours the
//! app straight away. Dark and light follow the system through libadwaita.
//!
//! Noctalia writes libadwaita's old named colours (`@define-color
//! accent_bg_color ...`). Since 1.6, libadwaita's own widgets read CSS
//! variables (`--accent-bg-color`) instead, so on those versions each named
//! colour the file defines is also set as the matching variable.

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
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let uses_variables = adw::major_version() > 1 || adw::minor_version() >= 6;
    provider.load_from_string(&with_variables(&text, uses_variables));
}

/// The palette CSS, plus a `:root` block that sets libadwaita's CSS
/// variables from the named colours it defines.
pub fn with_variables(css: &str, uses_variables: bool) -> String {
    if !uses_variables {
        return css.to_owned();
    }
    let defs: Vec<(&str, &str)> = css
        .lines()
        .filter_map(|l| l.trim().strip_prefix("@define-color"))
        .filter_map(|rest| {
            let (name, value) = rest.trim().split_once(char::is_whitespace)?;
            let value = value.trim().trim_end_matches(';').trim();
            let ok = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            (ok && !value.is_empty() && !value.contains('{')).then_some((name, value))
        })
        .collect();
    if defs.is_empty() {
        return css.to_owned();
    }
    let mut out = String::from(css);
    out.push_str("\n:root {\n");
    for (name, value) in defs {
        out.push_str(&format!("  --{}: {value};\n", name.replace('_', "-")));
    }
    out.push_str("}\n");
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn named_colours_become_variables() {
        let css = "@define-color accent_bg_color #c4c6ff;\n@define-color window_bg_color #131318;\n";
        let out = super::with_variables(css, true);
        assert!(out.contains("--accent-bg-color: #c4c6ff;"));
        assert!(out.contains("--window-bg-color: #131318;"));
        assert_eq!(super::with_variables(css, false), css);
    }
}
