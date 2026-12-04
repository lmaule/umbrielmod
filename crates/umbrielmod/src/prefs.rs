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

/// On by default.
pub fn follow_noctalia() -> bool {
    read()
        .get("follow_noctalia")
        .and_then(|i| i.as_bool())
        .unwrap_or(true)
}

pub fn set_follow_noctalia(on: bool) {
    let Some(p) = path() else { return };
    let mut doc = read();
    doc["follow_noctalia"] = value(on);
    if let Some(dir) = p.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(p, doc.to_string());
}
