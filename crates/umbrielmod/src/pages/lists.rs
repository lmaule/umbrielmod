//! Lists of rules: `[[window_rule]]`, `[[layer_rule]]`, `[[workspace]]`,
//! `[[scratchpad]]`. Each entry is edited as TOML in a small editor.

use std::rc::Rc;

use adw::prelude::*;

use crate::pages::{icon_button, text_editor};
use crate::rows::Ctx;
use crate::tables;

pub struct Kind {
    pub key: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub template: &'static str,
}

pub const WINDOW_RULES: Kind = Kind {
    key: "window_rule",
    title: "Window rules",
    description: "Applied top to bottom, so a later rule can override an earlier one.",
    template: "[[window_rule]]\nmatch.app_id = \"org.example.App\"\nfloating = true\n",
};

pub const LAYER_RULES: Kind = Kind {
    key: "layer_rule",
    title: "Layer rules",
    description: "For panels, launchers and notifications (layer-shell surfaces).",
    template: "[[layer_rule]]\nmatch.namespace = \"launcher\"\nblur = true\n",
};

pub const WORKSPACES: Kind = Kind {
    key: "workspace",
    title: "Workspace rules",
    description: "Settings for particular workspaces, such as a name, an output, or a different layout.",
    template: "[[workspace]]\nname = \"web\"\n",
};

pub const SCRATCHPADS: Kind = Kind {
    key: "scratchpad",
    title: "Scratchpads",
    description:
        "Named places to hide windows. With none listed there is one called default; adding one replaces it.",
    template: "[[scratchpad]]\nname = \"terminal\"\n",
};

pub fn build(ctx: &Ctx, page: &adw::PreferencesPage, kind: &'static Kind) {
    let entries = tables::entries(&ctx.state.borrow().set, kind.key);
    let g = adw::PreferencesGroup::builder()
        .title(format!("{} ({})", kind.title, entries.len()))
        .description(kind.description)
        .build();
    let add = gtk::Button::builder()
        .icon_name("list-add-symbolic")
        .tooltip_text("Add")
        .css_classes(["flat"])
        .build();
    g.set_header_suffix(Some(&add));
    {
        let ctx = ctx.clone();
        add.connect_clicked(move |_| {
            let c = ctx.clone();
            text_editor(
                &ctx,
                &format!("New {}", kind.title.to_lowercase()),
                kind.template,
                false,
                Rc::new(move |text| {
                    let t = tables::parse(kind.key, text)?;
                    c.apply_and_refresh(|s| tables::add(s, kind.key, t));
                    Ok(())
                }),
            );
        });
    }

    if entries.is_empty() {
        g.add(&adw::ActionRow::builder().title("None yet").build());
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
            sub = format!("{sub}  ·  in {file_name}");
        }
        let row = adw::ActionRow::builder()
            .title(gtk::glib::markup_escape_text(&format!("{}. {title}", i + 1)))
            .subtitle(gtk::glib::markup_escape_text(&sub))
            .activatable(true)
            .build();
        let next_same_file = entries.get(i + 1).is_some_and(|n| n.file == e.file);
        if next_same_file && !managed {
            let down = icon_button("go-down-symbolic", "Move down");
            let (c, file, index) = (ctx.clone(), e.file, e.index);
            down.connect_clicked(move |_| {
                c.apply_and_refresh(|s| tables::move_down(s, kind.key, file, index))
            });
            row.add_suffix(&down);
        }
        let open = {
            let (ctx, table, file, index) = (ctx.clone(), e.table.clone(), e.file, e.index);
            Rc::new(move || {
                let c = ctx.clone();
                text_editor(
                    &ctx,
                    kind.title,
                    &tables::render(kind.key, &table),
                    managed,
                    Rc::new(move |text| {
                        let t = tables::parse(kind.key, text)?;
                        c.apply_and_refresh(|s| tables::replace(s, kind.key, file, index, t));
                        Ok(())
                    }),
                );
            })
        };
        let edit = icon_button(
            if managed {
                "view-reveal-symbolic"
            } else {
                "document-edit-symbolic"
            },
            if managed { "View" } else { "Edit" },
        );
        let o = open.clone();
        edit.connect_clicked(move |_| o());
        row.connect_activated(move |_| open());
        row.add_suffix(&edit);
        if !managed {
            let delete = icon_button("user-trash-symbolic", "Remove");
            let (c, file, index) = (ctx.clone(), e.file, e.index);
            delete
                .connect_clicked(move |_| c.apply_and_refresh(|s| tables::remove(s, kind.key, file, index)));
            row.add_suffix(&delete);
        }
        g.add(&row);
    }
    page.add(&g);
}
