//! The app's own preferences, in `~/.config/umbrielmod/settings.toml`.

use std::fs;
use std::path::PathBuf;

use umbriel_config::toml_edit::{value, DocumentMut};

fn path() -> Option<PathBuf> {
    umbriel_config::paths::config_home().map(|c| c.join("umbrielmod/settings.toml"))
}

fn read() -> DocumentMut {
    path()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|t| t.parse().ok())
        .unwrap_or_default()
}

fn get_bool(key: &str, default: bool) -> bool {
    read().get(key).and_then(|i| i.as_bool()).unwrap_or(default)
}

fn set_bool(key: &str, on: bool) {
    let Some(p) = path() else { return };
    let mut doc = read();
    doc[key] = value(on);
    if let Some(dir) = p.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(p, doc.to_string());
}

/// On by default.
pub fn follow_noctalia() -> bool {
    get_bool("follow_noctalia", true)
}

pub fn set_follow_noctalia(on: bool) {
    set_bool("follow_noctalia", on);
}

/// The header's Advanced switch. Off by default.
pub fn show_advanced() -> bool {
    get_bool("show_advanced", false)
}

pub fn set_show_advanced(on: bool) {
    set_bool("show_advanced", on);
}
