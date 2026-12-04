//! Dotted config keys, as used by `umbriel config schema --json` and
//! `umbriel config set`: `appearance.blur.enabled`, `output."HDMI-A-1".scale`.

use std::fmt;

use crate::Error;

/// A parsed key path. Each segment is one table key.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeyPath(Vec<String>);

impl KeyPath {
    /// Parse a dotted key. Segments may be bare (`a-z A-Z 0-9 _ -`) or quoted
    /// with `"..."` (basic, with `\"` and `\\` escapes) or `'...'` (literal).
    pub fn parse(input: &str) -> Result<Self, Error> {
        let bad = |why: &str| Error::BadKey {
            key: input.to_owned(),
            reason: why.to_owned(),
        };
        let mut segments = Vec::new();
        let mut chars = input.trim().chars().peekable();
        loop {
            while chars.peek().is_some_and(|c| c.is_whitespace()) {
                chars.next();
            }
            let mut seg = String::new();
            match chars.peek() {
                None => return Err(bad("empty segment")),
                Some('"') => {
                    chars.next();
                    loop {
                        match chars.next() {
                            None => return Err(bad("unterminated quote")),
                            Some('"') => break,
                            Some('\\') => match chars.next() {
                                Some(c @ ('"' | '\\')) => seg.push(c),
                                _ => return Err(bad("unsupported escape")),
                            },
                            Some(c) => seg.push(c),
                        }
                    }
                }
                Some('\'') => {
                    chars.next();
                    loop {
                        match chars.next() {
                            None => return Err(bad("unterminated quote")),
                            Some('\'') => break,
                            Some(c) => seg.push(c),
                        }
                    }
                }
                Some(_) => {
                    while let Some(&c) = chars.peek() {
                        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                            seg.push(c);
                            chars.next();
                        } else {
                            break;
                        }
                    }
                    if seg.is_empty() {
                        return Err(bad("unexpected character"));
                    }
                }
            }
            segments.push(seg);
            while chars.peek().is_some_and(|c| c.is_whitespace()) {
                chars.next();
            }
            match chars.next() {
                None => break,
                Some('.') => continue,
                Some(_) => return Err(bad("expected '.' between segments")),
            }
        }
        Ok(Self(segments))
    }

    pub fn from_segments<I, S>(segments: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self(segments.into_iter().map(Into::into).collect())
    }

    pub fn segments(&self) -> &[String] {
        &self.0
    }

    pub fn first(&self) -> &str {
        &self.0[0]
    }
}

impl fmt::Display for KeyPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, seg) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(".")?;
            }
            let bare = !seg.is_empty()
                && seg
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            if bare {
                f.write_str(seg)?;
            } else {
                write!(f, "\"{}\"", seg.replace('\\', "\\\\").replace('"', "\\\""))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bare_and_quoted() {
        let k = KeyPath::parse(r#"output."HDMI-A-1".scale"#).unwrap();
        assert_eq!(k.segments(), ["output", "HDMI-A-1", "scale"]);
        let k = KeyPath::parse("keybinds.'Mod+Return'").unwrap();
        assert_eq!(k.segments(), ["keybinds", "Mod+Return"]);
        let k = KeyPath::parse("appearance.blur.enabled").unwrap();
        assert_eq!(k.to_string(), "appearance.blur.enabled");
    }

    #[test]
    fn display_quotes_when_needed() {
        let k = KeyPath::from_segments(["keybinds", "Mod+Shift+1"]);
        assert_eq!(k.to_string(), r#"keybinds."Mod+Shift+1""#);
        assert_eq!(KeyPath::parse(&k.to_string()).unwrap(), k);
    }

    #[test]
    fn rejects_bad_keys() {
        for bad in ["", "a..b", "a.", "a b", "\"open"] {
            assert!(KeyPath::parse(bad).is_err(), "{bad:?} should fail");
        }
    }
}
