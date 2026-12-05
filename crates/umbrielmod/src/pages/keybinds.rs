//! The Keybinds page: search, add, edit, record and conflict checks.

use std::rc::Rc;

use adw::prelude::*;
use gtk::gdk;

use crate::actions::ACTIONS;
use crate::keybinds::{self, Bind};
use crate::pages::icon_button;
use crate::rows::Ctx;

pub fn build(ctx: &Ctx, page: &adw::PreferencesPage) {
    let (binds, builtin) = keybinds::effective(&ctx.state.borrow().set);
    let conflicts = keybinds::conflicts(&binds);

    let top = adw::PreferencesGroup::new();
    if builtin {
        top.set_description(Some(
            "You're using Umbriel's built-in shortcuts. Your first change copies them into your config, \
             because a [keybinds] table replaces the built-in set.",
        ));
    }
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let search = gtk::SearchEntry::builder()
        .placeholder_text("Search keys or actions")
        .hexpand(true)
        .build();
    let add = gtk::Button::builder().label("Add shortcut").build();
    bar.append(&search);
    bar.append(&add);
    top.add(&bar);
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
                .map(|&i| format!("{} → {}", binds[i].chord, binds[i].action))
                .collect();
            let row = adw::ActionRow::builder()
                .title(names.join("   and   "))
                .css_classes(["warning"])
                .build();
            row.add_prefix(&gtk::Image::from_icon_name("dialog-warning-symbolic"));
            g.add(&row);
        }
        page.add(&g);
    }

    let g = adw::PreferencesGroup::builder()
        .title(format!("Shortcuts ({})", binds.len()))
        .build();
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    let in_conflict: Vec<usize> = conflicts.iter().flatten().copied().collect();
    for (i, b) in binds.iter().enumerate() {
        let mut subtitle = b.action.clone();
        let opts = b.options_summary();
        if !opts.is_empty() {
            subtitle.push_str(&format!("  ·  {opts}"));
        }
        if let Some(f) = b.file.filter(|&f| f != 0) {
            let name = ctx
                .state
                .borrow()
                .set
                .file(f)
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned());
            subtitle.push_str(&format!("  ·  in {}", name.unwrap_or_default()));
        }
        let row = adw::ActionRow::builder()
            .title(gtk::glib::markup_escape_text(&b.chord))
            .subtitle(gtk::glib::markup_escape_text(&subtitle))
            .activatable(true)
            .build();
        if in_conflict.contains(&i) {
            row.add_prefix(&gtk::Image::from_icon_name("dialog-warning-symbolic"));
        }
        let edit = icon_button("document-edit-symbolic", "Edit");
        let delete = icon_button("user-trash-symbolic", "Remove");
        row.add_suffix(&edit);
        row.add_suffix(&delete);
        let open = {
            let (ctx, b) = (ctx.clone(), b.clone());
            move || edit_dialog(&ctx, Some(b.clone()))
        };
        let open = Rc::new(open);
        let o = open.clone();
        row.connect_activated(move |_| o());
        edit.connect_clicked(move |_| open());
        let (c, chord) = (ctx.clone(), b.chord.clone());
        delete.connect_clicked(move |_| c.apply_and_refresh(|s| keybinds::remove(s, &chord)));
        list.append(&row);
    }
    let s = search.clone();
    list.set_filter_func(move |row| {
        let q = s.text().to_lowercase();
        if q.is_empty() {
            return true;
        }
        row.downcast_ref::<adw::ActionRow>().is_some_and(|r| {
            format!("{} {}", r.title(), r.subtitle().unwrap_or_default())
                .to_lowercase()
                .contains(&q)
        })
    });
    let l = list.clone();
    search.connect_search_changed(move |_| l.invalidate_filter());
    g.add(&list);
    page.add(&g);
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

    dlg.add_response("cancel", "Cancel");
    dlg.add_response("save", "Save");
    dlg.set_response_appearance("save", adw::ResponseAppearance::Suggested);
    dlg.set_default_response(Some("save"));
    dlg.set_close_response("cancel");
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
