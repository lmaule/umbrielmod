//! Hand-built groups for the pages that need more than a plain form.

mod advanced;
mod displays;
mod keybinds;
mod lists;
mod output_rows;
mod rule_form;
mod startup;

use std::rc::Rc;

use adw::prelude::*;

use crate::rows::Ctx;

pub fn extend(id: &str, ctx: &Ctx, page: &crate::card::Page) {
    match id {
        "keybinds" => keybinds::build(ctx, page),
        "displays" => displays::build(ctx, page),
        "rules" => {
            lists::build(ctx, page, &lists::WINDOW_RULES);
            lists::build(ctx, page, &lists::LAYER_RULES);
        }
        "workspaces" => lists::build(ctx, page, &lists::WORKSPACES),
        "scratchpads" => lists::build(ctx, page, &lists::SCRATCHPADS),
        "startup" => startup::build(ctx, page),
        "advanced" => advanced::build(ctx, page),
        _ => {}
    }
}

pub fn icon_button(icon: &str, tooltip: &str) -> gtk::Button {
    let b = gtk::Button::builder()
        .icon_name(icon)
        .tooltip_text(tooltip)
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    b.update_property(&[gtk::accessible::Property::Label(tooltip)]);
    b
}

/// Called with the editor's text; an `Err` is shown to the user.
pub type ApplyText = Rc<dyn Fn(&str) -> Result<(), String>>;

/// A dialog with a monospace text editor. `apply` returns an error message
/// to show, or closes the dialog on success.
pub fn text_editor(ctx: &Ctx, title: &str, initial: &str, read_only: bool, apply: ApplyText) {
    let dialog = adw::Dialog::builder()
        .title(title)
        .content_width(760)
        .content_height(560)
        .build();
    let buffer = gtk::TextBuffer::new(None);
    buffer.set_text(initial);
    let view = gtk::TextView::builder()
        .buffer(&buffer)
        .monospace(true)
        .editable(!read_only)
        .top_margin(12)
        .bottom_margin(12)
        .left_margin(12)
        .right_margin(12)
        .build();
    let error = gtk::Label::builder()
        .wrap(true)
        .xalign(0.0)
        .margin_start(12)
        .margin_end(12)
        .margin_top(6)
        .margin_bottom(6)
        .css_classes(["error"])
        .visible(false)
        .build();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.append(&gtk::ScrolledWindow::builder().vexpand(true).child(&view).build());
    body.append(&error);

    let header = adw::HeaderBar::new();
    if !read_only {
        let button = gtk::Button::builder()
            .label("Apply")
            .css_classes(["suggested-action"])
            .build();
        let (d, e) = (dialog.clone(), error.clone());
        button.connect_clicked(move |_| {
            let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
            match apply(text.as_str()) {
                Ok(()) => {
                    d.close();
                }
                Err(msg) => {
                    e.set_label(&msg);
                    e.set_visible(true);
                }
            }
        });
        header.pack_end(&button);
    }
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&body));
    dialog.set_child(Some(&toolbar));
    dialog.present(Some(&ctx.window));
}
