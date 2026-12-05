//! Displays: one group per monitor, connected or configured, with every
//! `output.<name>.*` setting from the schema.

use adw::prelude::*;
use umbriel_config::toml_edit::Item;
use umbriel_config::{KeyPath, SchemaOption};

use crate::rows::{self, Ctx};

struct Monitor {
    name: String,
    description: String,
    connected: bool,
}

fn quote(name: &str) -> String {
    KeyPath::from_segments([name]).to_string()
}

fn monitors(ctx: &Ctx) -> (Vec<Monitor>, Option<String>) {
    let st = ctx.state.borrow();
    let mut out: Vec<Monitor> = Vec::new();
    let mut error = None;
    match st.cli.outputs() {
        Ok(json) => {
            let list = json
                .as_array()
                .cloned()
                .or_else(|| json.get("outputs").and_then(|o| o.as_array().cloned()))
                .unwrap_or_default();
            for o in list {
                let Some(name) = o.get("name").and_then(|n| n.as_str()) else {
                    continue;
                };
                let field = |k: &str| o.get(k).and_then(|v| v.as_str()).unwrap_or("").to_owned();
                let description = match field("description") {
                    d if !d.is_empty() => d,
                    _ => format!("{} {}", field("make"), field("model")).trim().to_owned(),
                };
                out.push(Monitor {
                    name: name.to_owned(),
                    description,
                    connected: true,
                });
            }
        }
        Err(e) => error = Some(e.to_string()),
    }
    let output = KeyPath::from_segments(["output"]);
    for idx in st.set.definers(&output) {
        if let Some(t) = st.set.file(idx).get(&output).and_then(Item::as_table_like) {
            for (name, _) in t.iter() {
                if !out.iter().any(|m| m.name == name) {
                    out.push(Monitor {
                        name: name.to_owned(),
                        description: String::new(),
                        connected: false,
                    });
                }
            }
        }
    }
    (out, error)
}

pub fn build(ctx: &Ctx, page: &adw::PreferencesPage) {
    let (list, error) = monitors(ctx);
    let options: Vec<SchemaOption> = ctx
        .state
        .borrow()
        .schema
        .as_ref()
        .map(|s| {
            s.options
                .iter()
                .filter(|o| o.path.starts_with("output.<name>.") && !o.is_group() && !o.path.contains("[]"))
                .cloned()
                .collect()
        })
        .unwrap_or_default();

    if let Some(e) = &error {
        let g = adw::PreferencesGroup::builder()
            .description(format!(
                "Couldn't list connected monitors, so only monitors already in your config are shown. ({e})"
            ))
            .build();
        page.add(&g);
    }

    for m in &list {
        let status = if m.connected { "Connected" } else { "Not connected" };
        let desc = if m.description.is_empty() {
            status.to_owned()
        } else {
            format!("{}  ·  {status}", m.description)
        };
        let g = adw::PreferencesGroup::builder()
            .title(&m.name)
            .description(desc)
            .build();
        for o in &options {
            let mut o = o.clone();
            o.path = o.path.replacen("<name>", &quote(&m.name), 1);
            g.add(&rows::build(ctx, &o));
        }
        if options.is_empty() {
            g.add(
                &adw::ActionRow::builder()
                    .title("Umbriel's list of display settings wasn't available")
                    .build(),
            );
        }
        page.add(&g);
    }

    let g = adw::PreferencesGroup::builder()
        .title("Add a display")
        .description("By connector name, such as DP-2 or HDMI-A-1, or by make, model and serial.")
        .build();
    let add = adw::EntryRow::builder()
        .title("Name")
        .show_apply_button(true)
        .build();
    let c = ctx.clone();
    add.connect_apply(move |r| {
        let name = r.text().trim().to_owned();
        if name.is_empty() {
            return;
        }
        let key = KeyPath::from_segments(["output", name.as_str(), "enabled"]);
        c.apply_and_refresh(move |s| s.set(&key, true).map(|_| ()));
    });
    g.add(&add);
    page.add(&g);
}
