//! Finding the active config file and resolving include paths the way
//! Umbriel does.

use std::env;
use std::path::{Path, PathBuf};

/// `$XDG_CONFIG_HOME`, or `~/.config`.
pub fn config_home() -> Option<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| home().map(|h| h.join(".config")))
}

/// `$XDG_STATE_HOME`, or `~/.local/state`.
pub fn state_home() -> Option<PathBuf> {
    env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| home().map(|h| h.join(".local/state")))
}

fn home() -> Option<PathBuf> {
    env::var_os("HOME").filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// The user's own config path: `$XDG_CONFIG_HOME/umbriel/config.toml`. This
/// is where the app saves, even if Umbriel is currently falling back to a
/// system or packaged file.
pub fn user_config_path() -> Option<PathBuf> {
    config_home().map(|c| c.join("umbriel/config.toml"))
}

/// The file Umbriel would load without `-c`: the user file, then each
/// `$XDG_CONFIG_DIRS` entry. Returns `None` if none exist (Umbriel would then
/// use its packaged default).
pub fn find_active_config() -> Option<PathBuf> {
    if let Some(p) = user_config_path().filter(|p| p.is_file()) {
        return Some(p);
    }
    let dirs = env::var("XDG_CONFIG_DIRS")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "/etc/xdg".to_owned());
    dirs.split(':')
        .filter(|d| !d.is_empty())
        .map(|d| Path::new(d).join("umbriel/config.toml"))
        .find(|p| p.is_file())
}

/// Expand `~`, `$VAR` and `${VAR}` in an include entry and make it absolute
/// against the including file's directory. Unknown variables expand to "".
pub fn expand_include(entry: &str, base_dir: &Path) -> PathBuf {
    expand_with(entry, base_dir, |name| env::var(name).ok())
}

pub(crate) fn expand_with(entry: &str, base_dir: &Path, lookup: impl Fn(&str) -> Option<String>) -> PathBuf {
    let mut out = String::new();
    let mut rest = entry;
    if let Some(after) = rest.strip_prefix('~') {
        if after.is_empty() || after.starts_with('/') {
            out.push_str(&lookup("HOME").unwrap_or_default());
            rest = after;
        }
    }
    let mut chars = rest.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c != '$' {
            out.push(c);
            continue;
        }
        let tail = &rest[i + 1..];
        if let Some(inner) = tail.strip_prefix('{') {
            if let Some(end) = inner.find('}') {
                out.push_str(&lookup(&inner[..end]).unwrap_or_default());
                // skip '{' + name + '}'
                for _ in 0..end + 2 {
                    chars.next();
                }
                continue;
            }
        }
        let starts_name = tail
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_');
        let len = tail
            .find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
            .unwrap_or(tail.len());
        if !starts_name {
            out.push('$');
            continue;
        }
        out.push_str(&lookup(&tail[..len]).unwrap_or_default());
        for _ in 0..len {
            chars.next();
        }
    }
    let p = PathBuf::from(out);
    lexically_normal(&if p.is_absolute() { p } else { base_dir.join(p) })
}

/// Resolve `.` and `..` without touching the filesystem, like C++
/// `path::lexically_normal`.
pub fn lexically_normal(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(name: &str) -> Option<String> {
        match name {
            "HOME" => Some("/home/u".into()),
            "THEME" => Some("dark".into()),
            _ => None,
        }
    }

    #[test]
    fn expands_like_umbriel() {
        let base = Path::new("/home/u/.config/umbriel");
        assert_eq!(
            expand_with("~/x.toml", base, look),
            PathBuf::from("/home/u/x.toml")
        );
        assert_eq!(
            expand_with("themes/$THEME.toml", base, look),
            PathBuf::from("/home/u/.config/umbriel/themes/dark.toml")
        );
        assert_eq!(
            expand_with("${THEME}-x.toml", base, look),
            PathBuf::from("/home/u/.config/umbriel/dark-x.toml")
        );
        assert_eq!(
            expand_with("noctalia.toml", base, look),
            PathBuf::from("/home/u/.config/umbriel/noctalia.toml")
        );
        assert_eq!(
            expand_with("../x/$1.toml", base, look),
            PathBuf::from("/home/u/.config/x/$1.toml")
        );
        assert_eq!(
            expand_with("/abs/a.toml", base, look),
            PathBuf::from("/abs/a.toml")
        );
    }
}
