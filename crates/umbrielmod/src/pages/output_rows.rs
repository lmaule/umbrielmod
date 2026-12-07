//! Display settings that need more than the schema says: bit depth,
//! colour profile, screen effects and the workspace inventory. Values are
//! from the Umbriel docs (outputs.md, display-features.md, effects.md).

use std::rc::Rc;

use adw::prelude::*;
use umbriel_config::toml_edit::{Array, Value};
use umbriel_config::{KeyPath, SchemaOption};

use crate::choices::{dropdown, Choice};
use crate::rows::{self, Ctx, Marks};

/// Rows for `opt` (its path already names the output), or `None` when the
/// ordinary schema row is right. `leaf` is the path after
/// `output.<name>.`. An empty list hides the setting.
pub fn build(ctx: &Ctx, opt: &SchemaOption, leaf: &str) -> Option<Vec<gtk::Widget>> {
    let key = KeyPath::parse(&opt.path).ok()?;
    match leaf {
        "bit_depth" => Some(vec![bit_depth(ctx, &key, opt)]),
        "color_profile" => Some(vec![color_profile(ctx, &key)]),
        "screen_effect" | "screen_cast_effect" => Some(vec![screen_effect(ctx, &key)]),
        "workspaces" => Some(workspaces(ctx, &key, opt)),
        // Only a dynamic inventory has a minimum; the docs say not to
        // combine it with a fixed one.
        "min_workspaces" if !matches!(inventory(ctx, &sibling(&key, "workspaces")), Inventory::Dynamic) => {
            Some(Vec::new())
        }
        _ => None,
    }
}

fn sibling(key: &KeyPath, leaf: &str) -> KeyPath {
    let segs = key.segments();
    KeyPath::from_segments(segs[..segs.len() - 1].iter().map(String::as_str).chain([leaf]))
}

fn value(ctx: &Ctx, key: &KeyPath) -> Option<Value> {
    ctx.state
        .borrow()
        .set
        .get(key)
        .and_then(|(i, _)| i.as_value().cloned())
}

fn row(ctx: &Ctx, key: &KeyPath) -> (adw::ActionRow, Marks) {
    let path = key.segments().iter().map(String::as_str).collect::<Vec<_>>();
    let template = format!("output.<name>.{}", path[2..].join("."));
    let subtitle = crate::descriptions::get(&template).unwrap_or("");
    rows::marked_row(ctx, key, &rows::title(key), subtitle)
}

fn set(ctx: &Ctx, key: &KeyPath, marks: &Marks, v: Value) {
    ctx.set(key, v);
    marks.update(ctx, key);
}

fn unset(ctx: &Ctx, key: &KeyPath, marks: &Marks) {
    ctx.apply(|s| s.unset(key).map(|_| ()));
    marks.update(ctx, key);
}

/// `bit_depth` is 8 or 10, though the schema gives it as a range.
fn bit_depth(ctx: &Ctx, key: &KeyPath, opt: &SchemaOption) -> gtk::Widget {
    let (row, marks) = row(ctx, key);
    let default = opt
        .default
        .as_ref()
        .and_then(serde_json::Value::as_i64)
        .unwrap_or(8);
    let now = value(ctx, key).and_then(|v| v.as_integer()).unwrap_or(default);
    let mut depths = vec![8, 10];
    if !depths.contains(&now) {
        depths.push(now);
    }
    let items: Vec<Choice> = depths
        .iter()
        .map(|d| Choice {
            label: format!("{d}-bit"),
            is_default: *d == default,
        })
        .collect();
    let selected = depths.iter().position(|d| *d == now).unwrap_or(0);
    let dd = dropdown(&items, selected, "Bit depth");
    let (c, k, m) = (ctx.clone(), key.clone(), marks.clone());
    dd.connect_selected_notify(move |d| {
        if let Some(n) = depths.get(d.selected() as usize) {
            set(&c, &k, &m, (*n).into());
        }
    });
    row.add_suffix(&dd);
    row.set_activatable_widget(Some(&dd));
    row.upcast()
}

/// `color_profile`: none, the monitor's EDID, or a path to an ICC file.
fn color_profile(ctx: &Ctx, key: &KeyPath) -> gtk::Widget {
    #[derive(Clone)]
    enum Pick {
        Set(String),
        Choose,
    }
    let (row, marks) = row(ctx, key);
    let now = value(ctx, key)
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| "none".to_owned());
    let mut picks = vec![Pick::Set("none".into()), Pick::Set("edid".into())];
    let mut items = vec![
        Choice {
            label: "None".into(),
            is_default: true,
        },
        Choice {
            label: "From monitor (EDID)".into(),
            is_default: false,
        },
    ];
    let is_file = !matches!(now.as_str(), "none" | "edid");
    if is_file {
        let name = std::path::Path::new(&now)
            .file_name()
            .map_or(now.clone(), |n| n.to_string_lossy().into_owned());
        picks.push(Pick::Set(now.clone()));
        items.push(Choice {
            label: name,
            is_default: false,
        });
    }
    picks.push(Pick::Choose);
    items.push(Choice {
        label: "ICC profile file…".into(),
        is_default: false,
    });
    let selected = match now.as_str() {
        "none" => 0,
        "edid" => 1,
        _ => 2,
    };
    let dd = dropdown(&items, selected, "Color profile");
    if is_file {
        dd.set_tooltip_text(Some(&now));
    }
    let (c, k, m) = (ctx.clone(), key.clone(), marks.clone());
    dd.connect_selected_notify(move |d| match picks.get(d.selected() as usize) {
        Some(Pick::Set(v)) => set(&c, &k, &m, v.as_str().into()),
        Some(Pick::Choose) => choose_icc(&c, &k),
        None => {}
    });
    row.add_suffix(&dd);
    row.set_activatable_widget(Some(&dd));
    row.upcast()
}

fn choose_icc(ctx: &Ctx, key: &KeyPath) {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("ICC profiles"));
    filter.add_suffix("icc");
    filter.add_suffix("icm");
    let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let dialog = gtk::FileDialog::builder()
        .title("Choose an ICC profile")
        .filters(&filters)
        .default_filter(&filter)
        .modal(true)
        .build();
    let (c, k) = (ctx.clone(), key.clone());
    dialog.open(Some(&ctx.window), gtk::gio::Cancellable::NONE, move |res| {
        match res.ok().and_then(|f| f.path()) {
            Some(p) => {
                let p = p.to_string_lossy().into_owned();
                c.apply_and_refresh(|s| s.set(&k, p).map(|_| ()));
            }
            // Cancelled: put the menu back on the current value.
            None => (c.refresh)(),
        }
    });
}

/// Screen presets and pools defined in any config file, by name.
fn screen_effects(ctx: &Ctx) -> Vec<String> {
    let st = ctx.state.borrow();
    let mut out: Vec<String> = Vec::new();
    for f in st.set.files() {
        for table in ["preset", "pool"] {
            let Some(t) = f
                .get(&KeyPath::from_segments(["effects", table]))
                .and_then(|i| i.as_table_like())
            else {
                continue;
            };
            for (name, item) in t.iter() {
                let kind = item
                    .as_table_like()
                    .and_then(|t| t.get("kind"))
                    .and_then(|k| k.as_str());
                if kind == Some("screen") && !out.iter().any(|n| n == name) {
                    out.push(name.to_owned());
                }
            }
        }
    }
    out
}

/// `screen_effect` and `screen_cast_effect`: inherit the global one, turn
/// it off, or name a screen preset or pool.
fn screen_effect(ctx: &Ctx, key: &KeyPath) -> gtk::Widget {
    let (row, marks) = row(ctx, key);
    let now = value(ctx, key).and_then(|v| v.as_str().map(str::to_owned));
    let mut values: Vec<Option<String>> = vec![None, Some("off".into())];
    values.extend(screen_effects(ctx).into_iter().map(Some));
    if let Some(n) = &now {
        if !values.iter().any(|v| v.as_ref() == Some(n)) {
            values.push(Some(n.clone()));
        }
    }
    let items: Vec<Choice> = values
        .iter()
        .map(|v| Choice {
            label: match v.as_deref() {
                None => "Inherit".into(),
                Some("off") => "Off".into(),
                Some(name) => name.to_owned(),
            },
            is_default: v.is_none(),
        })
        .collect();
    let selected = values.iter().position(|v| *v == now).unwrap_or(0);
    let dd = dropdown(&items, selected, &rows::title(key));
    let (c, k, m) = (ctx.clone(), key.clone(), marks.clone());
    dd.connect_selected_notify(move |d| match values.get(d.selected() as usize) {
        Some(Some(v)) => set(&c, &k, &m, v.as_str().into()),
        Some(None) => unset(&c, &k, &m),
        None => {}
    });
    row.add_suffix(&dd);
    row.set_activatable_widget(Some(&dd));
    row.upcast()
}

enum Inventory {
    Dynamic,
    Count(i64),
    Names(Vec<String>),
}

fn inventory(ctx: &Ctx, key: &KeyPath) -> Inventory {
    match value(ctx, key) {
        Some(Value::Integer(n)) => Inventory::Count(*n.value()),
        Some(Value::Array(a)) => {
            Inventory::Names(a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
        }
        _ => Inventory::Dynamic,
    }
}

/// `workspaces`: dynamic, a fixed count, or a fixed list of names. The
/// count or names get a row of their own.
fn workspaces(ctx: &Ctx, key: &KeyPath, opt: &SchemaOption) -> Vec<gtk::Widget> {
    let (row, _marks) = row(ctx, key);
    let now = inventory(ctx, key);
    let items: Vec<Choice> = ["Dynamic", "Fixed number", "Named list"]
        .iter()
        .enumerate()
        .map(|(i, l)| Choice {
            label: (*l).to_owned(),
            is_default: i == 0,
        })
        .collect();
    let selected = match &now {
        Inventory::Dynamic => 0,
        Inventory::Count(_) => 1,
        Inventory::Names(_) => 2,
    };
    let dd = dropdown(&items, selected, "Workspaces");
    let count_now = match &now {
        Inventory::Count(n) => *n,
        Inventory::Names(n) => n.len().max(1) as i64,
        Inventory::Dynamic => 4,
    };
    {
        let (c, k) = (ctx.clone(), key.clone());
        let min = sibling(key, "min_workspaces");
        dd.connect_selected_notify(move |d| {
            let new: Value = match d.selected() {
                0 => "dynamic".into(),
                1 => count_now.into(),
                _ => Value::Array((1..=count_now).map(|i| i.to_string()).collect::<Array>()),
            };
            let (k, min) = (k.clone(), min.clone());
            c.apply_and_refresh(move |s| {
                if !matches!(new, Value::String(_)) {
                    s.unset(&min)?;
                }
                s.set(&k, new).map(|_| ())
            });
        });
    }
    row.add_suffix(&dd);
    row.set_activatable_widget(Some(&dd));
    let mut out: Vec<gtk::Widget> = vec![row.upcast()];

    match now {
        Inventory::Dynamic => {}
        Inventory::Count(n) => {
            let r = adw::ActionRow::builder().title("Number of workspaces").build();
            let (c, k) = (ctx.clone(), key.clone());
            let set: Rc<dyn Fn(Value)> = Rc::new(move |v| c.set(&k, v));
            r.add_suffix(&rows::stepper(
                opt.min.unwrap_or(1.0),
                opt.max.unwrap_or(100.0),
                1.0,
                n as f64,
                true,
                "",
                set,
                |v| (v.round() as i64).into(),
            ));
            out.push(r.upcast());
        }
        Inventory::Names(names) => {
            let r = adw::ActionRow::builder()
                .title("Workspace names")
                .subtitle("In order, separated by commas")
                .build();
            let (c, k, toast) = (ctx.clone(), key.clone(), ctx.toast.clone());
            let entry = rows::text_entry(&names.join(", "), move |t| {
                let names: Vec<&str> = t.split(',').map(str::trim).filter(|n| !n.is_empty()).collect();
                if names.is_empty() {
                    toast("Give at least one name, or pick Dynamic");
                    return Err(());
                }
                c.set(&k, Value::Array(names.into_iter().collect::<Array>()));
                Ok(())
            });
            r.add_suffix(&entry);
            out.push(r.upcast());
        }
    }
    out
}
