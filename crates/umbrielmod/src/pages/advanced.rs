//! Advanced: the config files, with a raw TOML editor for each.

use std::rc::Rc;

use adw::prelude::*;

use crate::pages::{icon_button, text_editor};
use crate::rows::Ctx;

pub fn build(ctx: &Ctx, page: &adw::PreferencesPage) {
    let g = adw::PreferencesGroup::builder()
        .title("Config files")
        .description(
            "Edit a file as text for anything without its own page, such as [global_shortcuts], \
             [[security_context_rule]] or [[input.device]]. Umbriel checks it when you save.",
        )
        .build();
    let files: Vec<(usize, String, String, bool)> = {
        let st = ctx.state.borrow();
        st.set
            .files()
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let what = if f.is_managed() {
                    "Written by Noctalia, read only"
                } else if i == 0 && !f.exists {
                    "Main file, created when you save"
                } else if i == 0 {
                    "Main file"
                } else {
                    "Included"
                };
                let modified = if f.is_modified() { ", unsaved changes" } else { "" };
                (
                    i,
                    f.path.display().to_string(),
                    format!("{what}{modified}"),
                    f.is_managed(),
                )
            })
            .collect()
    };
    for (idx, path, what, managed) in files {
        let row = adw::ActionRow::builder()
            .title(gtk::glib::markup_escape_text(&path))
            .subtitle(what)
            .activatable(true)
            .build();
        let open = {
            let ctx = ctx.clone();
            Rc::new(move || {
                let text = ctx.state.borrow().set.file(idx).doc.to_string();
                let c = ctx.clone();
                text_editor(
                    &ctx,
                    "Edit as text",
                    &text,
                    managed,
                    Rc::new(move |t| {
                        let r = c.state.borrow_mut().edit(|s| s.replace_text(idx, t));
                        match r {
                            Ok(()) => {
                                (c.changed)();
                                let refresh = c.refresh.clone();
                                gtk::glib::idle_add_local_once(move || refresh());
                                Ok(())
                            }
                            Err(e) => Err(e.to_string()),
                        }
                    }),
                );
            })
        };
        let button = icon_button(
            if managed {
                "view-reveal-symbolic"
            } else {
                "document-edit-symbolic"
            },
            if managed { "View" } else { "Edit as text" },
        );
        let o = open.clone();
        button.connect_clicked(move |_| o());
        row.connect_activated(move |_| open());
        row.add_suffix(&button);
        g.add(&row);
    }
    page.add(&g);
}
