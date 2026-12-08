//! Lists of rules: `[[window_rule]]`, `[[layer_rule]]`, `[[workspace]]`,
//! `[[scratchpad]]`. Each entry opens in a form built from the schema, with
//! the TOML editor as a fallback.

use adw::prelude::*;

use crate::pages::icon_button;
use crate::pages::rule_form::{self, Existing};
use crate::rows::Ctx;
use crate::tables;

pub struct Kind {
    pub key: &'static str,
    pub title: &'static str,
    /// "window rule", for "Add window rule" and "Edit window rule".
    pub singular: &'static str,
    pub description: &'static str,
    /// Shown when the list is empty: what an entry does, then an example.
    pub empty_text: &'static str,
    pub example_caption: &'static str,
    pub template: &'static str,
    /// Under "Applies to" in the form.
    pub match_hint: &'static str,
}

pub const WINDOW_RULES: Kind = Kind {
    key: "window_rule",
    title: "Window rules",
    singular: "window rule",
    description: "Applied top to bottom, so a later rule can override an earlier one.",
    empty_text: "A window rule changes how matching windows open, for example making them float or \
                 start on a particular workspace.",
    example_caption: "For example, this rule makes every Firefox window float:",
    template: "[[window_rule]]\nmatch.app_id = \"firefox\"\nfloating = true\n",
    match_hint:
        "Fill in one or more to choose the windows this rule changes. Leave all empty to change every window.",
};

pub const LAYER_RULES: Kind = Kind {
    key: "layer_rule",
    title: "Layer rules",
    singular: "layer rule",
    description: "For panels, launchers and notifications (layer-shell surfaces).",
    empty_text: "A layer rule changes how panels, launchers and notifications are drawn, such as \
                 blurring what's behind them.",
    example_caption: "For example, this rule blurs the background behind your launcher:",
    template: "[[layer_rule]]\nmatch.namespace = \"launcher\"\nblur = true\n",
    match_hint: "Fill in one or more to choose the surfaces this rule changes.",
};

pub const WORKSPACES: Kind = Kind {
    key: "workspace",
    title: "Workspace rules",
    singular: "workspace rule",
    description: "Settings for particular workspaces, such as a name, an output, or a different layout.",
    empty_text: "A workspace rule gives one workspace its own name, display or layout.",
    example_caption: "For example, this names a workspace \"web\":",
    template: "[[workspace]]\nname = \"web\"\n",
    match_hint: "Choose the workspace this rule is for.",
};

pub const SCRATCHPADS: Kind = Kind {
    key: "scratchpad",
    title: "Scratchpads",
    singular: "scratchpad",
    description: "Named places to hide windows and call them back with a shortcut.",
    empty_text: "You have one scratchpad, called default. Add your own to keep, for example, a \
                 terminal one shortcut away. Adding one replaces the default.",
    example_caption: "For example:",
    template: "[[scratchpad]]\nname = \"terminal\"\n",
    match_hint: "Choose the windows that go in this scratchpad.",
};

/// The template without its `[[kind]]` header, for the empty state.
fn example(kind: &Kind) -> String {
    kind.template
        .lines()
        .filter(|l| !l.starts_with("[["))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn build(ctx: &Ctx, page: &crate::card::Page, kind: &'static Kind) {
    let entries = tables::entries(&ctx.state.borrow().set, kind.key);
    let title = if entries.is_empty() {
        kind.title.to_owned()
    } else {
        format!("{} ({})", kind.title, entries.len())
    };
    let g = adw::PreferencesGroup::builder().title(title).build();
    if !entries.is_empty() {
        g.set_description(Some(kind.description));
    }

    let add = gtk::Button::builder()
        .label(format!("Add {}", kind.singular))
        .halign(gtk::Align::Start)
        .css_classes(["um-add"])
        .build();
    {
        let ctx = ctx.clone();
        add.connect_clicked(move |_| rule_form::open(&ctx, kind, None));
    }

    if entries.is_empty() {
        let empty = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(8)
            .css_classes(["um-empty"])
            .build();
        empty.append(
            &gtk::Label::builder()
                .label(kind.empty_text)
                .wrap(true)
                .xalign(0.0)
                .css_classes(["um-empty-text"])
                .build(),
        );
        empty.append(
            &gtk::Label::builder()
                .label(kind.example_caption)
                .wrap(true)
                .xalign(0.0)
                .css_classes(["um-empty-text"])
                .build(),
        );
        empty.append(
            &gtk::Label::builder()
                .label(example(kind))
                .xalign(0.0)
                .selectable(true)
                .focusable(false)
                .css_classes(["um-empty-example"])
                .build(),
        );
        add.set_margin_top(6);
        empty.append(&add);
        g.add(&empty);
        page.add(&g);
        return;
    }

    for (i, e) in entries.iter().enumerate() {
        let (title, subtitle) = tables::summary(&e.table);
        let (file_name, managed) = {
            let st = ctx.state.borrow();
            let f = st.set.file(e.file);
            (
                f.path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                f.is_managed(),
            )
        };
        let mut sub = subtitle;
        if e.file != 0 {
            sub = format!("{sub}, in {file_name}");
        }
        let row = adw::ActionRow::builder()
            .title(gtk::glib::markup_escape_text(&format!("{}. {title}", i + 1)))
            .subtitle(gtk::glib::markup_escape_text(&sub))
            .activatable(true)
            .tooltip_text(if managed {
                "Set by Noctalia. Click to view."
            } else {
                "Click to edit"
            })
            .build();
        let next_same_file = entries.get(i + 1).is_some_and(|n| n.file == e.file);
        if next_same_file && !managed {
            let down = icon_button("um-arrow-down-symbolic", "Move down");
            let (c, file, index) = (ctx.clone(), e.file, e.index);
            down.connect_clicked(move |_| {
                c.apply_and_refresh(|s| tables::move_down(s, kind.key, file, index))
            });
            row.add_suffix(&down);
        }
        row.add_suffix(&gtk::Image::from_icon_name(if managed {
            "um-eye-symbolic"
        } else {
            "um-pencil-symbolic"
        }));
        let existing = Existing {
            table: e.table.clone(),
            file: e.file,
            index: e.index,
        };
        let c = ctx.clone();
        row.connect_activated(move |_| {
            if managed {
                rule_form::open_text(&c, kind, Some(existing.clone()));
            } else {
                rule_form::open(&c, kind, Some(existing.clone()));
            }
        });
        g.add(&row);
    }
    add.set_margin_top(10);
    g.add(&add);
    page.add(&g);
}
