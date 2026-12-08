//! The Keybinds page: search, add, edit, record and conflict checks.

use adw::prelude::*;
use gtk::gdk;

use crate::actions::ACTIONS;
use umbriel_config::KeyPath;

use crate::keybinds::{self, Bind};
use crate::rows::Ctx;

/// Sections of the shortcut list, in the order shown.
const CATEGORIES: &[&str] = &[
    "Launch apps",
    "Focus",
    "Move windows",
    "Windows",
    "Workspaces",
    "Session and system",
];

/// Which section an action goes in.
fn category(action: &str) -> &'static str {
    let name = action.split_whitespace().next().unwrap_or("");
    if name.starts_with("spawn") {
        "Launch apps"
    } else if name.starts_with("workspace-") || name.contains("-to-workspace") {
        "Workspaces"
    } else if name.contains("-focus") || name.starts_with("focus-") {
        "Focus"
    } else if name.contains("-move") || name.contains("-consume") || name.contains("-swap") {
        "Move windows"
    } else if name.starts_with("window-") || name.starts_with("column-") {
        "Windows"
    } else {
        "Session and system"
    }
}

/// An action in plain words: "workspace-switch 3" -> "Switch to workspace 3".
pub fn friendly(action: &str) -> String {
    let (name, args) = action.split_once(' ').unwrap_or((action, ""));
    let args = args.trim();
    if name == "spawn" || name == "spawn-floating" {
        let what = args.split_whitespace().next().unwrap_or("a command");
        let what = what.rsplit('/').next().unwrap_or(what);
        return if name == "spawn" {
            format!("Run {what}")
        } else {
            format!("Run {what} floating")
        };
    }
    let Some((_, _, desc)) = ACTIONS.iter().find(|(n, _, _)| *n == name) else {
        return action.to_owned();
    };
    let mut d = desc.to_string();
    if args.is_empty() {
        // "Close the focused window, or the given window" -> the first part.
        if let Some(i) = d.find(", or ") {
            d.truncate(i);
        }
        return d;
    }
    for noun in ["workspace", "output", "window", "scratchpad", "layout", "submap"] {
        let selected = format!("the selected {noun}");
        if d.contains(&selected) {
            if let Some(i) = d.find(", or ") {
                d.truncate(i);
            }
            return d.replace(&selected, &format!("{noun} {args}"));
        }
    }
    if let Some(i) = d.find(", or ") {
        d.truncate(i);
    }
    format!("{d} ({args})")
}

/// How one key of a chord is shown on its keycap.
fn key_label(part: &str, mod_key: &str) -> String {
    match part {
        "Mod" => mod_key.to_owned(),
        "Left" => "←".into(),
        "Right" => "→".into(),
        "Up" => "↑".into(),
        "Down" => "↓".into(),
        "Comma" => ",".into(),
        "Period" => ".".into(),
        "Escape" => "Esc".into(),
        "Return" => "Enter".into(),
        "WheelUp" => "Scroll up".into(),
        "WheelDown" => "Scroll down".into(),
        p if p.starts_with("KP_") => format!("Num {}", &p[3..]),
        p if p.starts_with("XF86") => p[4..].to_owned(),
        p => p.to_owned(),
    }
}

/// A chord as keycaps, `[Super] + [Shift] + [H]`.
fn keycaps(chord: &str, mod_key: &str) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 3);
    for (i, part) in chord.split('+').enumerate() {
        if i > 0 {
            b.append(
                &gtk::Label::builder()
                    .label("+")
                    .css_classes(["um-chord-plus"])
                    .build(),
            );
        }
        b.append(
            &gtk::Label::builder()
                .label(key_label(part.trim(), mod_key))
                .css_classes(["um-keycap"])
                .build(),
        );
    }
    b
}

pub fn build(ctx: &Ctx, page: &crate::card::Page) {
    let (binds, builtin) = keybinds::effective(&ctx.state.borrow().set);
    let conflicts = keybinds::conflicts(&binds);
    let mod_key = ctx
        .state
        .borrow()
        .set
        .get(&KeyPath::from_segments(["general", "mod_key"]))
        .and_then(|(i, _)| i.as_str().map(str::to_owned))
        .unwrap_or_else(|| "Super".to_owned());

    let top = adw::PreferencesGroup::new();
    let column = gtk::Box::new(gtk::Orientation::Vertical, 12);
    if builtin {
        // Say up front that editing copies the defaults into the config.
        let note = gtk::Box::builder().spacing(12).css_classes(["um-note"]).build();
        note.append(
            &gtk::Label::builder()
                .label(
                    "You're using Umbriel's default shortcuts. To change one, Umbriel Settings first \
                     copies the whole set into your config, because your own list replaces the defaults.",
                )
                .wrap(true)
                .xalign(0.0)
                .hexpand(true)
                .build(),
        );
        let copy = gtk::Button::builder()
            .label("Customise shortcuts")
            .valign(gtk::Align::Center)
            .css_classes(["um-add"])
            .tooltip_text("Copy the default shortcuts into your config")
            .build();
        let c = ctx.clone();
        copy.connect_clicked(move |_| c.apply_and_refresh(keybinds::customise));
        note.append(&copy);
        column.append(&note);
    }
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let search = gtk::SearchEntry::builder()
        .placeholder_text("Search keys or actions")
        .hexpand(true)
        .build();
    let add = gtk::Button::builder()
        .label("Add shortcut")
        .css_classes(["um-add"])
        .build();
    bar.append(&search);
    bar.append(&add);
    column.append(&bar);
    top.add(&column);
    page.add(&top);
    {
        let ctx = ctx.clone();
        add.connect_clicked(move |_| edit_dialog(&ctx, None));
    }

    if !conflicts.is_empty() {
        let g = adw::PreferencesGroup::builder()
            .title("Conflicts")
            .description("These are the same keys written differently. Umbriel uses only one of them.")
            .build();
        for group in &conflicts {
            let names: Vec<String> = group
                .iter()
                .map(|&i| format!("{}: {}", binds[i].chord, friendly(&binds[i].action)))
                .collect();
            let row = adw::ActionRow::builder()
                .title(gtk::glib::markup_escape_text(&names.join("   and   ")))
                .css_classes(["warning"])
                .build();
            row.add_prefix(&gtk::Image::from_icon_name("um-alert-triangle-symbolic"));
            g.add(&row);
        }
        page.add(&g);
    }

    // Merge binds that do the same thing (Mod+Left and Mod+H) into one row.
    let in_conflict: Vec<usize> = conflicts.iter().flatten().copied().collect();
    let mut merged: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, b) in binds.iter().enumerate() {
        let k = format!("{}\u{0}{}\u{0}{}", b.action, b.options_summary(), b.submap);
        match merged.iter_mut().find(|(m, _)| *m == k) {
            Some((_, v)) => v.push(i),
            None => merged.push((k, vec![i])),
        }
    }

    let mut sections: Vec<(gtk::ListBox, Option<crate::card::Card>, Vec<String>)> = Vec::new();
    for cat in CATEGORIES {
        let rows: Vec<&Vec<usize>> = merged
            .iter()
            .map(|(_, v)| v)
            .filter(|v| category(&binds[v[0]].action) == *cat)
            .collect();
        if rows.is_empty() {
            continue;
        }
        let g = adw::PreferencesGroup::builder().title(*cat).build();
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .css_classes(["boxed-list"])
            .build();
        let mut haystacks = Vec::new();
        for idxs in rows {
            let first = &binds[idxs[0]];
            let mut title = friendly(&first.action);
            if first.action.is_empty() {
                title = "Nothing on press".to_owned();
            }
            let opts = first.options_summary();
            let mut tip = first.action.clone();
            if !opts.is_empty() {
                tip.push_str(&format!(" ({opts})"));
            }
            if let Some(f) = first.file.filter(|&f| f != 0) {
                let name = ctx
                    .state
                    .borrow()
                    .set
                    .file(f)
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned());
                tip.push_str(&format!(", in {}", name.unwrap_or_default()));
            }
            let row = adw::ActionRow::builder()
                .title(gtk::glib::markup_escape_text(&title))
                .subtitle(gtk::glib::markup_escape_text(&opts))
                .activatable(true)
                .tooltip_text(&tip)
                .build();
            if opts.is_empty() {
                row.set_subtitle("");
            }
            if idxs.iter().any(|i| in_conflict.contains(i)) {
                row.add_prefix(&gtk::Image::from_icon_name("um-alert-triangle-symbolic"));
            }
            let chords = gtk::Box::builder().spacing(2).valign(gtk::Align::Center).build();
            for (n, &i) in idxs.iter().enumerate() {
                if n > 0 {
                    chords.append(
                        &gtk::Label::builder()
                            .label("or")
                            .css_classes(["um-chord-or"])
                            .build(),
                    );
                }
                let b = &binds[i];
                let button = gtk::Button::builder()
                    .child(&keycaps(&b.chord, &mod_key))
                    .css_classes(["flat", "um-chord"])
                    .tooltip_text(format!("Edit {}", b.chord))
                    .build();
                button.update_property(&[gtk::accessible::Property::Label(&format!("Edit {}", b.chord))]);
                let (c, b) = (ctx.clone(), b.clone());
                button.connect_clicked(move |_| edit_dialog(&c, Some(b.clone())));
                chords.append(&button);
            }
            row.add_suffix(&chords);
            let (c, b) = (ctx.clone(), first.clone());
            row.connect_activated(move |_| edit_dialog(&c, Some(b.clone())));
            haystacks.push(
                idxs.iter()
                    .map(|&i| format!("{} {} {}", binds[i].chord, binds[i].action, title))
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase(),
            );
            list.append(&row);
        }
        g.add(&list);
        let card = page.add(&g);
        sections.push((list, card, haystacks));
    }

    // Search: filter rows, hide sections with no match, open the rest.
    let sections = std::rc::Rc::new(sections);
    for (list, _, hay) in sections.iter() {
        let (s, hay) = (search.clone(), hay.clone());
        list.set_filter_func(move |row| {
            let q = s.text().to_lowercase();
            q.is_empty()
                || hay
                    .get(row.index() as usize)
                    .is_some_and(|h| h.contains(q.trim()))
        });
    }
    // While searching, every category shows under its title, not as tabs.
    let page = page.clone();
    search.connect_search_changed(move |s| {
        let q = s.text().to_lowercase();
        let q = q.trim();
        page.set_show_all(!q.is_empty());
        for (list, card, hay) in sections.iter() {
            list.invalidate_filter();
            let any = q.is_empty() || hay.iter().any(|h| h.contains(q));
            if let Some(card) = card {
                card.set_matches(any);
            }
        }
    });
}

fn edit_dialog(ctx: &Ctx, existing: Option<Bind>) {
    let bind = existing.clone().unwrap_or_else(|| Bind::new("", ""));
    let dlg = adw::AlertDialog::new(
        Some(if existing.is_some() {
            "Edit shortcut"
        } else {
            "Add shortcut"
        }),
        None,
    );

    let keys = adw::EntryRow::builder()
        .title("Keys, like Mod+Shift+Q")
        .text(&bind.chord)
        .build();
    let record = gtk::ToggleButton::builder()
        .label("Record")
        .valign(gtk::Align::Center)
        .tooltip_text("Press the keys to use")
        .build();
    keys.add_suffix(&record);
    let action = adw::EntryRow::builder()
        .title("Action, like spawn kitty")
        .text(&bind.action)
        .build();
    let first = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    first.append(&keys);
    first.append(&action);

    // Matching actions, shown while typing.
    let suggestions = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .visible(false)
        .build();
    {
        let (sugg, act) = (suggestions.clone(), action.clone());
        action.connect_changed(move |e| {
            while let Some(child) = sugg.first_child() {
                sugg.remove(&child);
            }
            let text = e.text().to_lowercase();
            let word = text.split_whitespace().next().unwrap_or("");
            let exact = ACTIONS.iter().any(|(n, _, _)| *n == word) && text.contains(' ');
            if word.len() < 2 || exact {
                sugg.set_visible(false);
                return;
            }
            let matches: Vec<_> = ACTIONS
                .iter()
                .filter(|(n, _, _)| n.contains(word))
                .take(5)
                .collect();
            for (name, args, desc) in &matches {
                let row = adw::ActionRow::builder()
                    .title(gtk::glib::markup_escape_text(&format!("{name} {args}")))
                    .subtitle(gtk::glib::markup_escape_text(desc))
                    .activatable(true)
                    .build();
                let (a, n, has_args) = (act.clone(), name.to_string(), !args.is_empty());
                row.connect_activated(move |_| {
                    a.set_text(&if has_args { format!("{n} ") } else { n.clone() });
                    a.set_position(-1);
                    a.grab_focus();
                });
                sugg.append(&row);
            }
            sugg.set_visible(!matches.is_empty());
        });
    }

    let repeat = adw::SwitchRow::builder()
        .title("Repeat while held")
        .active(bind.repeat)
        .build();
    let locked = adw::SwitchRow::builder()
        .title("Works on the lock screen")
        .active(bind.allow_when_locked)
        .build();
    let inhibited = adw::SwitchRow::builder()
        .title("Works when an app inhibits shortcuts")
        .active(bind.allow_when_inhibited)
        .build();
    let second = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    second.append(&repeat);
    second.append(&locked);
    second.append(&inhibited);

    let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    body.append(&first);
    body.append(&suggestions);
    body.append(&second);
    body.append(&gtk::LinkButton::with_label(
        "https://docs.noctalia.dev/umbriel/actions/",
        "All actions",
    ));
    dlg.set_extra_child(Some(&body));

    // Recording: the next non-modifier key press becomes the chord.
    let controller = gtk::EventControllerKey::new();
    controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let (rec, k) = (record.clone(), keys.clone());
        controller.connect_key_pressed(move |c, _keyval, keycode, state| {
            if !rec.is_active() {
                return gtk::glib::Propagation::Proceed;
            }
            let Some(widget) = c.widget() else {
                return gtk::glib::Propagation::Proceed;
            };
            let base = widget
                .display()
                .translate_key(keycode, gdk::ModifierType::empty(), c.group() as i32)
                .map(|(key, ..)| key);
            let Some(name) = base.and_then(|k| k.name()) else {
                return gtk::glib::Propagation::Stop;
            };
            if is_modifier(&name) {
                return gtk::glib::Propagation::Stop;
            }
            k.set_text(&chord_text(state, &name));
            rec.set_active(false);
            gtk::glib::Propagation::Stop
        });
    }
    dlg.add_controller(controller);
    {
        let d = dlg.clone();
        record.connect_toggled(move |r| {
            let top = d
                .root()
                .and_then(|root| root.surface())
                .and_then(|s| s.downcast::<gdk::Toplevel>().ok());
            if let Some(top) = top {
                // Let the compositor pass bound shortcuts through to us.
                if r.is_active() {
                    top.inhibit_system_shortcuts(None::<&gdk::Event>);
                } else {
                    top.restore_system_shortcuts();
                }
            }
            r.set_label(if r.is_active() { "Press keys…" } else { "Record" });
        });
    }

    if existing.is_some() {
        dlg.add_response("remove", "Remove");
        dlg.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
    }
    dlg.add_response("cancel", "Cancel");
    dlg.add_response("save", "Save");
    dlg.set_response_appearance("save", adw::ResponseAppearance::Suggested);
    dlg.set_default_response(Some("save"));
    dlg.set_close_response("cancel");
    if let Some(e) = &existing {
        let (c, chord) = (ctx.clone(), e.chord.clone());
        dlg.connect_response(Some("remove"), move |_, _| {
            c.apply_and_refresh(|s| keybinds::remove(s, &chord));
        });
    }
    let ctx2 = ctx.clone();
    dlg.connect_response(Some("save"), move |_, _| {
        let mut b = bind.clone();
        b.chord = keys.text().trim().to_owned();
        b.action = action.text().trim().to_owned();
        b.repeat = repeat.is_active();
        b.allow_when_locked = locked.is_active();
        b.allow_when_inhibited = inhibited.is_active();
        if b.chord.is_empty() || (b.action.is_empty() && b.release.is_none()) {
            (ctx2.toast)("A shortcut needs keys and an action");
            return;
        }
        let old = existing.as_ref().map(|e| e.chord.clone());
        ctx2.apply_and_refresh(|s| keybinds::put(s, old.as_deref(), &b));
    });
    dlg.present(Some(&ctx.window));
}

fn is_modifier(name: &str) -> bool {
    matches!(
        name,
        "Shift_L"
            | "Shift_R"
            | "Control_L"
            | "Control_R"
            | "Alt_L"
            | "Alt_R"
            | "Super_L"
            | "Super_R"
            | "Meta_L"
            | "Meta_R"
            | "Hyper_L"
            | "Hyper_R"
            | "ISO_Level3_Shift"
            | "Caps_Lock"
            | "Num_Lock"
    )
}

/// `Mod+Ctrl+Alt+Shift+Key`, the order Umbriel's examples use. Super is
/// written as `Mod`, which follows `general.mod_key`.
fn chord_text(state: gdk::ModifierType, key: &str) -> String {
    let mut parts = Vec::new();
    if state.contains(gdk::ModifierType::SUPER_MASK) {
        parts.push("Mod".to_owned());
    }
    if state.contains(gdk::ModifierType::CONTROL_MASK) {
        parts.push("Ctrl".to_owned());
    }
    if state.contains(gdk::ModifierType::ALT_MASK) {
        parts.push("Alt".to_owned());
    }
    if state.contains(gdk::ModifierType::SHIFT_MASK) {
        parts.push("Shift".to_owned());
    }
    parts.push(key_name(key));
    parts.join("+")
}

/// `q` -> `Q`, `comma` -> `Comma`, `XF86AudioMute` unchanged.
fn key_name(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() => c.to_ascii_uppercase().to_string() + chars.as_str(),
        _ => name.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_action_names() {
        assert_eq!(friendly("workspace-switch 3"), "Switch to workspace 3");
        assert_eq!(friendly("window-close"), "Close the focused window");
        assert_eq!(friendly("spawn kitty"), "Run kitty");
        assert_eq!(friendly("window-focus-left"), "Focus the window to the left");
        assert_eq!(category("window-move-to-workspace 2"), "Workspaces");
        assert_eq!(category("column-move-left"), "Move windows");
        assert_eq!(key_label("KP_4", "Super"), "Num 4");
    }

    #[test]
    fn chord_text_matches_umbriel_style() {
        let s = gdk::ModifierType::SUPER_MASK | gdk::ModifierType::SHIFT_MASK;
        assert_eq!(chord_text(s, "q"), "Mod+Shift+Q");
        assert_eq!(chord_text(gdk::ModifierType::SUPER_MASK, "comma"), "Mod+Comma");
        assert_eq!(
            chord_text(gdk::ModifierType::empty(), "XF86AudioMute"),
            "XF86AudioMute"
        );
    }
}
