//! Reading and writing `[keybinds]`, without GTK.

use umbriel_config::toml_edit::{InlineTable, Item, Value};
use umbriel_config::{ConfigSet, Error, KeyPath};

/// One bind as the page shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Bind {
    pub chord: String,
    pub action: String,
    pub release: Option<String>,
    pub repeat: bool,
    pub allow_when_locked: bool,
    pub allow_when_inhibited: bool,
    pub cooldown_ms: i64,
    pub submap: String,
    /// The file it is set in, or `None` for Umbriel's built-in binds.
    pub file: Option<usize>,
}

impl Bind {
    pub fn new(chord: &str, action: &str) -> Self {
        Self {
            chord: chord.to_owned(),
            action: action.to_owned(),
            release: None,
            repeat: true,
            allow_when_locked: false,
            allow_when_inhibited: false,
            cooldown_ms: 0,
            submap: String::new(),
            file: None,
        }
    }

    fn from_item(chord: &str, item: &Item, file: usize) -> Option<Self> {
        let mut b = Bind::new(chord, "");
        b.file = Some(file);
        if let Some(s) = item.as_str() {
            b.action = s.to_owned();
            return Some(b);
        }
        let t = item.as_table_like()?;
        let s = |k: &str| t.get(k).and_then(Item::as_str).map(str::to_owned);
        let flag = |k: &str, d: bool| t.get(k).and_then(Item::as_bool).unwrap_or(d);
        b.action = s("action").unwrap_or_default();
        b.release = s("release");
        b.repeat = flag("repeat", true);
        b.allow_when_locked = flag("allow_when_locked", false);
        b.allow_when_inhibited = flag("allow_when_inhibited", false);
        b.cooldown_ms = t.get("cooldown_ms").and_then(Item::as_integer).unwrap_or(0);
        b.submap = s("submap").unwrap_or_default();
        Some(b)
    }

    /// A plain string when every option is at its default, else an inline
    /// table with only the options that differ.
    pub fn to_value(&self) -> Value {
        let plain = self.release.is_none()
            && self.repeat
            && !self.allow_when_locked
            && !self.allow_when_inhibited
            && self.cooldown_ms == 0
            && self.submap.is_empty();
        if plain {
            return Value::from(self.action.as_str());
        }
        let mut t = InlineTable::new();
        if !self.action.is_empty() {
            t.insert("action", self.action.as_str().into());
        }
        if let Some(r) = &self.release {
            t.insert("release", r.as_str().into());
        }
        if !self.repeat {
            t.insert("repeat", false.into());
        }
        if self.allow_when_locked {
            t.insert("allow_when_locked", true.into());
        }
        if self.allow_when_inhibited {
            t.insert("allow_when_inhibited", true.into());
        }
        if self.cooldown_ms != 0 {
            t.insert("cooldown_ms", self.cooldown_ms.into());
        }
        if !self.submap.is_empty() {
            t.insert("submap", self.submap.as_str().into());
        }
        Value::InlineTable(t)
    }

    /// Short description of non-default options.
    pub fn options_summary(&self) -> String {
        let mut parts = Vec::new();
        if !self.repeat {
            parts.push("no repeat".to_owned());
        }
        if self.allow_when_locked {
            parts.push("works when locked".to_owned());
        }
        if self.allow_when_inhibited {
            parts.push("works when inhibited".to_owned());
        }
        if self.cooldown_ms != 0 {
            parts.push(format!("{} ms cooldown", self.cooldown_ms));
        }
        if !self.submap.is_empty() {
            parts.push(format!("enters submap {}", self.submap));
        }
        if let Some(r) = &self.release {
            parts.push(format!("on release: {r}"));
        }
        parts.join(", ")
    }
}

fn keybinds_key() -> KeyPath {
    KeyPath::from_segments(["keybinds"])
}

fn bind_key(chord: &str) -> KeyPath {
    KeyPath::from_segments(["keybinds", chord])
}

/// The binds in effect. Files merge in Umbriel's order, so a chord in a
/// later file replaces the same chord from an earlier one. With no
/// `[keybinds]` anywhere, Umbriel's built-in set applies.
pub fn effective(set: &ConfigSet) -> (Vec<Bind>, bool) {
    let mut out: Vec<Bind> = Vec::new();
    let mut any = false;
    for &idx in set.precedence() {
        let Some(table) = set.file(idx).get(&keybinds_key()).and_then(Item::as_table_like) else {
            continue;
        };
        any = true;
        for (chord, item) in table.iter() {
            if let Some(b) = Bind::from_item(chord, item, idx) {
                out.retain(|o| o.chord != b.chord);
                out.push(b);
            }
        }
    }
    if any {
        (out, false)
    } else {
        (builtin(), true)
    }
}

/// Copy the built-in binds into the main file, so the first edit doesn't
/// silently drop them (defining `[keybinds]` replaces the built-in set).
fn materialize(set: &mut ConfigSet) -> Result<(), Error> {
    if !effective(set).1 {
        return Ok(());
    }
    for b in builtin() {
        set.set_in(0, &bind_key(&b.chord), Item::Value(b.to_value()))?;
    }
    Ok(())
}

/// Copy the built-in binds into the config on purpose, from the
/// "Customise shortcuts" button.
pub fn customise(set: &mut ConfigSet) -> Result<(), Error> {
    materialize(set)
}

/// Add or replace a bind. `old_chord` is the chord being edited, if any.
pub fn put(set: &mut ConfigSet, old_chord: Option<&str>, bind: &Bind) -> Result<(), Error> {
    materialize(set)?;
    if let Some(old) = old_chord.filter(|o| *o != bind.chord) {
        remove_one(set, old)?;
    }
    set.set(&bind_key(&bind.chord), bind.to_value())?;
    Ok(())
}

pub fn remove(set: &mut ConfigSet, chord: &str) -> Result<(), Error> {
    materialize(set)?;
    remove_one(set, chord)
}

fn remove_one(set: &mut ConfigSet, chord: &str) -> Result<(), Error> {
    // Remove it from every file, or an earlier file's copy would show through.
    while set.unset(&bind_key(chord))?.is_some() {}
    Ok(())
}

/// A comparable form of a chord: modifiers in a fixed order, names folded,
/// so `Shift+Mod+q` and `Mod+Shift+Q` match.
pub fn normalize(chord: &str) -> String {
    let mut mods = Vec::new();
    let parts: Vec<&str> = chord.split('+').map(str::trim).collect();
    let (key, modifiers) = parts.split_last().map(|(k, m)| (*k, m)).unwrap_or(("", &[]));
    for m in modifiers {
        let m = match m.to_ascii_lowercase().as_str() {
            "control" | "ctrl" => "ctrl".to_owned(),
            "logo" | "win" | "super" => "super".to_owned(),
            other => other.to_owned(),
        };
        if !mods.contains(&m) {
            mods.push(m);
        }
    }
    mods.sort();
    mods.push(key.to_ascii_lowercase());
    mods.join("+")
}

/// Groups of binds that Umbriel treats as the same chord.
pub fn conflicts(binds: &[Bind]) -> Vec<Vec<usize>> {
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, b) in binds.iter().enumerate() {
        let k = format!("{}\u{0}{}", b.submap, normalize(&b.chord));
        match groups.iter_mut().find(|(g, _)| *g == k) {
            Some((_, v)) => v.push(i),
            None => groups.push((k, vec![i])),
        }
    }
    groups
        .into_iter()
        .map(|(_, v)| v)
        .filter(|v| v.len() > 1)
        .collect()
}

/// Umbriel's built-in binds (`defaultKeybinds()` in keybind_parse.cpp).
pub fn builtin() -> Vec<Bind> {
    let mut v = Vec::new();
    let mut add = |chord: &str, action: &str| v.push(Bind::new(chord, action));
    add("Mod+Escape", "session-quit");
    add("Mod+Q", "window-close");
    add("Mod+F1", "window-focus-next");
    for (keys, action) in [
        (["Left", "H"], "window-focus-left"),
        (["Right", "L"], "window-focus-right"),
        (["Up", "K"], "window-focus-up"),
        (["Down", "J"], "window-focus-down"),
    ] {
        for k in keys {
            add(&format!("Mod+{k}"), action);
        }
    }
    for (keys, action) in [
        (["Left", "H"], "column-move-left"),
        (["Right", "L"], "column-move-right"),
        (["Up", "K"], "window-move-up"),
        (["Down", "J"], "window-move-down"),
    ] {
        for k in keys {
            add(&format!("Mod+Shift+{k}"), action);
        }
    }
    add("Mod+Comma", "window-consume-left");
    add("Mod+Period", "window-consume-right");
    add("Mod+Ctrl+Comma", "window-consume-from-left");
    add("Mod+Ctrl+Period", "window-consume-from-right");
    add("Mod+R", "window-cycle-primary-extent");
    add("Mod+Shift+R", "window-cycle-primary-extent-back");
    add("Mod+F", "window-toggle-fullscreen");
    add("Mod+Ctrl+F", "window-toggle-maximize");
    add("Mod+M", "window-toggle-maximize-to-edges");
    add("Mod+T", "window-toggle-floating");
    add("Mod+P", "window-toggle-pinned");
    add("Mod+W", "column-toggle-tabbed");
    add("Mod+O", "overview-toggle");
    for n in 1..=9 {
        add(&format!("Mod+{n}"), &format!("workspace-switch {n}"));
        add(&format!("Mod+KP_{n}"), &format!("workspace-switch {n}"));
        add(
            &format!("Mod+Shift+{n}"),
            &format!("window-move-to-workspace {n}"),
        );
        add(
            &format!("Mod+Shift+KP_{n}"),
            &format!("window-move-to-workspace {n}"),
        );
    }
    add("Mod+WheelUp", "window-focus-left");
    add("Mod+WheelDown", "window-focus-right");
    for b in &mut v {
        if b.action == "window-close" || b.action == "overview-toggle" {
            b.repeat = false;
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn load(text: &str) -> (tempfile::TempDir, ConfigSet) {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.toml");
        fs::write(&p, text).unwrap();
        let set = ConfigSet::load(&p).unwrap();
        (dir, set)
    }

    #[test]
    fn reads_strings_and_tables() {
        let (_d, set) = load("[keybinds]\n\"Mod+Q\" = { action = \"window-close\", repeat = false }\n\"Mod+1\" = \"workspace-switch 1\"\n");
        let (binds, builtin) = effective(&set);
        assert!(!builtin);
        assert_eq!(binds.len(), 2);
        assert!(!binds[0].repeat);
        assert_eq!(binds[0].options_summary(), "no repeat");
        assert_eq!(binds[1].to_value().as_str(), Some("workspace-switch 1"));
    }

    #[test]
    fn first_edit_copies_builtin_binds() {
        let (_d, mut set) = load("[general]\nxwayland = true\n");
        let (binds, builtin) = effective(&set);
        assert!(builtin);
        let n = binds.len();
        put(&mut set, None, &Bind::new("Mod+Return", "spawn kitty")).unwrap();
        let (binds, builtin) = effective(&set);
        assert!(!builtin);
        assert_eq!(binds.len(), n + 1);
        assert!(set
            .main()
            .doc
            .to_string()
            .contains("\"Mod+Q\" = { action = \"window-close\", repeat = false }"));
    }

    #[test]
    fn rename_and_remove() {
        let (_d, mut set) = load("[keybinds]\n\"Mod+Q\" = \"window-close\"\n");
        let mut b = Bind::new("Mod+Shift+Q", "window-close");
        b.allow_when_locked = true;
        put(&mut set, Some("Mod+Q"), &b).unwrap();
        assert_eq!(
            set.main().doc.to_string(),
            "[keybinds]\n\"Mod+Shift+Q\" = { action = \"window-close\", allow_when_locked = true }\n"
        );
        remove(&mut set, "Mod+Shift+Q").unwrap();
        assert_eq!(set.main().doc.to_string(), "[keybinds]\n");
    }

    #[test]
    fn customise_copies_once() {
        let (_d, mut set) = load("");
        customise(&mut set).unwrap();
        let n = effective(&set).0.len();
        assert_eq!(n, builtin().len());
        customise(&mut set).unwrap();
        assert_eq!(effective(&set).0.len(), n);
    }

    #[test]
    fn finds_equivalent_chords() {
        let binds = vec![
            Bind::new("Mod+Shift+Q", "a"),
            Bind::new("Shift+Mod+q", "b"),
            Bind::new("Mod+Ctrl+Q", "c"),
            Bind::new("Mod+Control+q", "d"),
            Bind::new("Mod+Q", "e"),
        ];
        assert_eq!(conflicts(&binds), vec![vec![0, 1], vec![2, 3]]);
    }
}
