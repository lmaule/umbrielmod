//! A form for one entry of a rule list, built from the `<kind>[].*`
//! options in Umbriel's schema. Fields left empty are left out of the
//! entry, keys the form doesn't know are kept, and "Edit as TOML" opens the
//! text editor for anything the form can't express.

use std::rc::Rc;

use adw::prelude::*;
use umbriel_config::toml_edit::{Item, Table, Value};
use umbriel_config::SchemaOption;

use crate::pages::lists::Kind;
use crate::pages::text_editor;
use crate::rows::Ctx;
use crate::sections::humanize;
use crate::tables;

/// Where the entry lives, when editing an existing one.
#[derive(Clone)]
pub struct Existing {
    pub table: Table,
    pub file: usize,
    pub index: usize,
}

/// The schema fields for one kind of list entry, `match.*` first.
pub fn fields(ctx: &Ctx, kind: &Kind) -> Vec<SchemaOption> {
    let prefix = format!("{}[].", kind.key);
    let st = ctx.state.borrow();
    let mut out: Vec<SchemaOption> = st
        .schema
        .as_ref()
        .map(|s| {
            s.options
                .iter()
                .filter(|o| o.path.starts_with(&prefix) && !o.is_group())
                .filter(|o| !o.path[prefix.len()..].contains("[]"))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    out.sort_by_key(|o| !o.path[prefix.len()..].starts_with("match."));
    out
}

/// A field's input, and how to read a value back from it.
enum Input {
    Entry(adw::EntryRow, SchemaOption),
    Choice(adw::ComboRow, Vec<Option<Value>>),
}

fn value_text(item: Option<&Item>) -> String {
    match item.and_then(Item::as_value) {
        Some(Value::String(s)) => s.value().clone(),
        Some(v) => v.clone().decorated("", "").to_string(),
        None => String::new(),
    }
}

impl Input {
    fn new(opt: &SchemaOption, path: &[&str], current: Option<&Item>) -> (Self, gtk::Widget) {
        let title = if path.first() == Some(&"match") && path.len() > 1 {
            humanize(&path[1..].join(" "))
        } else {
            humanize(&path.join(" "))
        };
        let tooltip = path.join(".");
        if opt.kind == "bool" || !opt.values.is_empty() {
            let (labels, values): (Vec<String>, Vec<Option<Value>>) = if opt.kind == "bool" {
                (
                    vec!["Not set".into(), "Yes".into(), "No".into()],
                    vec![None, Some(true.into()), Some(false.into())],
                )
            } else {
                std::iter::once(("Not set".to_owned(), None))
                    .chain(
                        opt.values
                            .iter()
                            .map(|v| (humanize(v), Some(Value::from(v.as_str())))),
                    )
                    .unzip()
            };
            let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
            let row = adw::ComboRow::builder()
                .title(&title)
                .model(&gtk::StringList::new(&refs))
                .tooltip_text(&tooltip)
                .build();
            let now = value_text(current);
            if let Some(i) = values.iter().position(|v| {
                v.as_ref()
                    .is_some_and(|v| value_text(Some(&Item::Value(v.clone()))) == now)
            }) {
                row.set_selected(i as u32);
            }
            let w = row.clone().upcast();
            (Input::Choice(row, values), w)
        } else {
            let hint = match opt.kind.as_str() {
                "int" | "float" => " (number)",
                "color" => " (colour, like #RRGGBBAA)",
                "string" => "",
                _ => " (TOML value)",
            };
            let row = adw::EntryRow::builder()
                .title(format!("{title}{hint}"))
                .text(value_text(current))
                .tooltip_text(&tooltip)
                .build();
            let w = row.clone().upcast();
            (Input::Entry(row, opt.clone()), w)
        }
    }

    /// The value to write, `Ok(None)` to leave it out, or an error.
    fn value(&self) -> Result<Option<Value>, String> {
        match self {
            Input::Choice(row, values) => Ok(values.get(row.selected() as usize).cloned().flatten()),
            Input::Entry(row, opt) => {
                let text = row.text().trim().to_owned();
                if text.is_empty() {
                    return Ok(None);
                }
                let name = row.title();
                let bad = |what: &str| format!("{name}: enter {what}");
                Ok(Some(match opt.kind.as_str() {
                    "int" => text.parse::<i64>().map_err(|_| bad("a whole number"))?.into(),
                    "float" => text.parse::<f64>().map_err(|_| bad("a number"))?.into(),
                    "string" | "color" => text.as_str().into(),
                    _ => text.parse::<Value>().map_err(|_| bad("a valid TOML value"))?,
                }))
            }
        }
    }
}

/// Open the form. Falls back to the text editor when the schema lists no
/// fields for this kind.
pub fn open(ctx: &Ctx, kind: &'static Kind, existing: Option<Existing>) {
    let fields = fields(ctx, kind);
    if fields.is_empty() {
        open_text(ctx, kind, existing);
        return;
    }
    let table = existing.as_ref().map(|e| e.table.clone()).unwrap_or_default();
    let prefix = format!("{}[].", kind.key);

    let page = adw::PreferencesPage::new();
    let matching = adw::PreferencesGroup::builder()
        .title("Applies to")
        .description(kind.match_hint)
        .build();
    let settings = adw::PreferencesGroup::builder().title("Settings").build();
    let mut inputs: Vec<(Vec<String>, Input)> = Vec::new();
    for o in &fields {
        let rel = &o.path[prefix.len()..];
        let path: Vec<&str> = rel.split('.').collect();
        let (input, widget) = Input::new(o, &path, tables::get_path(&table, &path));
        if path.first() == Some(&"match") {
            matching.add(&widget);
        } else {
            settings.add(&widget);
        }
        inputs.push((path.iter().map(|s| s.to_string()).collect(), input));
    }
    if fields
        .iter()
        .any(|o| o.path[prefix.len()..].starts_with("match."))
    {
        page.add(&matching);
    }
    if fields
        .iter()
        .any(|o| !o.path[prefix.len()..].starts_with("match."))
    {
        page.add(&settings);
    }
    let error = gtk::Label::builder()
        .wrap(true)
        .xalign(0.0)
        .css_classes(["error"])
        .visible(false)
        .build();
    let error_group = adw::PreferencesGroup::new();
    error_group.add(&error);
    page.add(&error_group);

    let dialog = adw::Dialog::builder()
        .title(if existing.is_some() {
            format!("Edit {}", kind.singular)
        } else {
            format!("Add {}", kind.singular)
        })
        .content_width(560)
        .content_height(620)
        .build();
    let header = adw::HeaderBar::new();
    header.set_show_end_title_buttons(false);
    header.set_show_start_title_buttons(false);
    let cancel = gtk::Button::with_label("Cancel");
    let save = gtk::Button::builder()
        .label(if existing.is_some() { "Save" } else { "Add" })
        .css_classes(["suggested-action"])
        .build();
    header.pack_start(&cancel);
    header.pack_end(&save);

    // Bottom bar: Edit as TOML, and Remove for an existing entry.
    let bottom = gtk::Box::builder()
        .spacing(8)
        .margin_start(12)
        .margin_end(12)
        .margin_top(8)
        .margin_bottom(8)
        .build();
    let as_toml = gtk::Button::builder()
        .label("Edit as TOML")
        .css_classes(["flat"])
        .tooltip_text("For settings the form doesn't show")
        .build();
    bottom.append(&as_toml);
    bottom.append(&gtk::Box::builder().hexpand(true).build());
    if existing.is_some() {
        let remove = gtk::Button::builder()
            .label(format!("Remove {}", kind.singular))
            .css_classes(["flat", "error"])
            .build();
        let (c, d, e) = (ctx.clone(), dialog.clone(), existing.clone());
        remove.connect_clicked(move |_| {
            if let Some(e) = &e {
                let (file, index) = (e.file, e.index);
                c.apply_and_refresh(|s| tables::remove(s, kind.key, file, index));
            }
            d.close();
        });
        bottom.append(&remove);
    }

    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&page));
    view.add_bottom_bar(&bottom);
    dialog.set_child(Some(&view));

    {
        let d = dialog.clone();
        cancel.connect_clicked(move |_| {
            d.close();
        });
    }
    {
        let (c, d, e) = (ctx.clone(), dialog.clone(), existing.clone());
        as_toml.connect_clicked(move |_| {
            d.close();
            open_text(&c, kind, e.clone());
        });
    }
    let inputs = Rc::new(inputs);
    {
        let (c, d) = (ctx.clone(), dialog.clone());
        save.connect_clicked(move |_| {
            let mut t = table.clone();
            for (path, input) in inputs.iter() {
                match input.value() {
                    Ok(v) => {
                        let p: Vec<&str> = path.iter().map(String::as_str).collect();
                        tables::set_path(&mut t, &p, v);
                    }
                    Err(msg) => {
                        error.set_label(&msg);
                        error.set_visible(true);
                        return;
                    }
                }
            }
            match &existing {
                Some(e) => {
                    let (file, index) = (e.file, e.index);
                    c.apply_and_refresh(move |s| tables::replace(s, kind.key, file, index, t));
                }
                None => c.apply_and_refresh(move |s| tables::add(s, kind.key, t)),
            }
            d.close();
        });
    }
    dialog.present(Some(&ctx.window));
}

/// The TOML editor for one entry, read-only for Noctalia's own files.
pub fn open_text(ctx: &Ctx, kind: &'static Kind, existing: Option<Existing>) {
    let c = ctx.clone();
    match existing {
        None => text_editor(
            ctx,
            &format!("Add {}", kind.singular),
            kind.template,
            false,
            Rc::new(move |text| {
                let t = tables::parse(kind.key, text)?;
                c.apply_and_refresh(|s| tables::add(s, kind.key, t));
                Ok(())
            }),
        ),
        Some(e) => {
            let managed = ctx.state.borrow().set.file(e.file).is_managed();
            let (file, index) = (e.file, e.index);
            text_editor(
                ctx,
                &format!("Edit {}", kind.singular),
                &tables::render(kind.key, &e.table),
                managed,
                Rc::new(move |text| {
                    let t = tables::parse(kind.key, text)?;
                    c.apply_and_refresh(|s| tables::replace(s, kind.key, file, index, t));
                    Ok(())
                }),
            )
        }
    }
}
