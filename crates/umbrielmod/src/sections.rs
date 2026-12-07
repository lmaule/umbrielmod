//! The sidebar's pages and which config sections each one shows.

use umbriel_config::SchemaOption;

pub struct Section {
    pub id: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    /// Top-level config tables shown as automatic forms on this page.
    pub tables: &'static [&'static str],
    /// Has hand-built groups below the automatic ones (see `pages`).
    pub custom: bool,
    /// Page on docs.noctalia.dev/umbriel/.
    pub docs: &'static str,
}

pub const SECTIONS: &[Section] = &[
    Section {
        id: "general",
        title: "General",
        icon: "um-settings-symbolic",
        tables: &["general", "events", "screencast", "overview", "hot_corners"],
        custom: false,
        docs: "configuration",
    },
    Section {
        id: "appearance",
        title: "Appearance",
        icon: "um-palette-symbolic",
        tables: &["appearance", "colors"],
        custom: false,
        docs: "appearance",
    },
    Section {
        id: "animation",
        title: "Animation",
        icon: "um-wave-sine-symbolic",
        tables: &["animation"],
        custom: false,
        docs: "animation",
    },
    Section {
        id: "effects",
        title: "Effects",
        icon: "um-sparkles-symbolic",
        tables: &["effects"],
        custom: false,
        docs: "effects",
    },
    Section {
        id: "layout",
        title: "Layout",
        icon: "um-layout-columns-symbolic",
        tables: &["layout"],
        custom: false,
        docs: "layout",
    },
    Section {
        id: "workspaces",
        title: "Workspaces",
        icon: "um-layout-grid-symbolic",
        tables: &["workspaces"],
        custom: true,
        docs: "workspaces",
    },
    Section {
        id: "rules",
        title: "Window rules",
        icon: "um-app-window-symbolic",
        tables: &[],
        custom: true,
        docs: "window-rules",
    },
    Section {
        id: "scratchpads",
        title: "Scratchpads",
        icon: "um-stack-2-symbolic",
        tables: &[],
        custom: true,
        docs: "scratchpads",
    },
    Section {
        id: "displays",
        title: "Displays",
        icon: "um-device-desktop-symbolic",
        tables: &[],
        custom: true,
        docs: "outputs",
    },
    Section {
        id: "input",
        title: "Input",
        icon: "um-mouse-symbolic",
        tables: &["input"],
        custom: false,
        docs: "input",
    },
    Section {
        id: "keybinds",
        title: "Keybinds",
        icon: "um-keyboard-symbolic",
        tables: &[],
        custom: true,
        docs: "keybinds",
    },
    Section {
        id: "startup",
        title: "Startup and environment",
        icon: "um-rocket-symbolic",
        tables: &[],
        custom: true,
        docs: "configuration",
    },
    Section {
        id: "advanced",
        title: "Advanced",
        icon: "um-tool-symbolic",
        tables: &["drm"],
        custom: true,
        docs: "configuration",
    },
];

/// Pages that start a new group in the sidebar, which shows a small gap
/// above them: look, windows, devices, then behaviour.
pub const GROUP_STARTS: &[&str] = &["appearance", "layout", "displays", "keybinds", "advanced"];

/// Keys that have their own editor on another page.
const HAND_BUILT: &[&str] = &["general.autostart"];

/// Leaf options a page shows as automatic form rows. Rule lists (`name[]`)
/// and user-named tables (`<name>`) need hand-built pages.
pub fn auto_options<'a>(section: &Section, options: &'a [SchemaOption]) -> Vec<&'a SchemaOption> {
    options
        .iter()
        .filter(|o| !o.is_group())
        .filter(|o| !o.path.contains("[]") && !o.path.contains('<'))
        .filter(|o| section.tables.contains(&o.section()))
        .filter(|o| !HAND_BUILT.contains(&o.path.as_str()))
        .collect()
}

/// Tables shown only with the Advanced switch on.
const ADVANCED_TABLES: &[&str] = &["drm"];

/// Expert settings: hardware tables, and values only editable as raw TOML.
pub fn is_advanced(o: &SchemaOption) -> bool {
    ADVANCED_TABLES.contains(&o.section())
        || !matches!(
            o.kind.as_str(),
            "bool" | "int" | "float" | "string" | "enum" | "color"
        )
}

/// `border_width` -> `Border width`, `prefer_no_csd` -> `Prefer no CSD`.
pub fn humanize(key: &str) -> String {
    const UPPER: &[&str] = &[
        "csd", "ssd", "vrr", "hdr", "xkb", "dpms", "gpu", "drm", "icc", "sdr", "id", "ipc",
    ];
    let words = key
        .split(['_', '-'])
        .map(|w| {
            if UPPER.contains(&w) {
                w.to_uppercase()
            } else {
                w.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The group an option belongs to: its path without the last segment, so
/// `appearance.blur.radius` goes in `appearance.blur`.
pub fn group_of(path: &str) -> &str {
    path.rsplit_once('.').map_or(path, |(head, _)| head)
}

/// A group's heading: `appearance.blur` -> `Blur`, `input.keyboard` ->
/// `Keyboard`, a bare section -> its own name.
pub fn group_title(group: &str) -> String {
    humanize(group.rsplit('.').next().unwrap_or(group))
}

/// A card's heading. Subtables of `colors` read "Border colours" rather
/// than a bare "Border", which would clash with Appearance's own cards.
pub fn card_title(group: &str) -> String {
    // A table's own keys get a card named for what they do, rather than
    // repeating the page's name.
    let own = match group {
        "general" => Some("Behaviour"),
        "appearance" => Some("Windows"),
        "animation" => Some("All animations"),
        "effects" => Some("All effects"),
        "layout" => Some("Tiling"),
        "workspaces" => Some("Workspace defaults"),
        "input" => Some("All devices"),
        "drm" => Some("Graphics hardware"),
        _ => None,
    };
    if let Some(t) = own {
        return t.to_owned();
    }
    match group.split_once('.') {
        Some(("colors", _)) => format!("{} colours", group_title(group)),
        None if group == "colors" => "Colours".to_owned(),
        _ => group_title(group),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(humanize("border_width"), "Border width");
        assert_eq!(humanize("prefer_no_csd"), "Prefer no CSD");
        assert_eq!(group_of("appearance.blur.radius"), "appearance.blur");
        assert_eq!(group_title("appearance.blur"), "Blur");
        assert_eq!(group_title("general"), "General");
        assert_eq!(card_title("appearance"), "Windows");
        assert_eq!(card_title("colors.border"), "Border colours");
        assert_eq!(card_title("colors"), "Colours");
        assert_eq!(card_title("appearance.blur"), "Blur");
    }

    #[test]
    fn every_table_has_one_page() {
        let mut seen = std::collections::HashSet::new();
        for s in SECTIONS {
            for t in s.tables {
                assert!(seen.insert(*t), "{t} is on two pages");
            }
        }
    }
}
