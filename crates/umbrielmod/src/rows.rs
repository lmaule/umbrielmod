//! One form row per schema option, picked by the option's type.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use umbriel_config::toml_edit::Value;
use umbriel_config::{Error, KeyPath, SchemaOption};

use crate::sections::humanize;
use crate::state::State;

/// What a row needs from the window.
#[derive(Clone)]
pub struct Ctx {
    pub state: Rc<RefCell<State>>,
    /// Refresh the header (unsaved count, undo).
    pub changed: Rc<dyn Fn()>,
    /// Rebuild the visible page, after a reset or undo.
    pub refresh: Rc<dyn Fn()>,
    pub toast: Rc<dyn Fn(&str)>,
    pub window: adw::ApplicationWindow,
}

impl Ctx {
    pub fn apply(&self, f: impl FnOnce(&mut umbriel_config::ConfigSet) -> Result<(), Error>) {
        let result = self.state.borrow_mut().edit(f);
        match result {
            Ok(()) => (self.changed)(),
            Err(e) => (self.toast)(&e.to_string()),
        }
    }

    pub fn set(&self, key: &KeyPath, value: impl Into<Value>) {
        let value = value.into();
        self.apply(|s| s.set(key, value).map(|_| ()));
    }

    /// Apply an edit, then rebuild the page once the current signal
    /// handler has returned.
    pub fn apply_and_refresh(&self, f: impl FnOnce(&mut umbriel_config::ConfigSet) -> Result<(), Error>) {
        self.apply(f);
        let refresh = self.refresh.clone();
        gtk::glib::idle_add_local_once(move || refresh());
    }
}

/// Where the current value comes from.
struct Current {
    value: Option<Value>,
    /// Set in one of the user's own files, so it can be reset.
    user_set: bool,
    /// Set by Noctalia's generated file.
    from_noctalia: bool,
}

fn current(ctx: &Ctx, key: &KeyPath) -> Current {
    let st = ctx.state.borrow();
    match st.set.get(key) {
        Some((item, idx)) => {
            let managed = st.set.file(idx).is_managed();
            Current {
                value: item.as_value().cloned(),
                user_set: !managed,
                from_noctalia: managed,
            }
        }
        None => Current {
            value: None,
            user_set: false,
            from_noctalia: false,
        },
    }
}

pub fn build(ctx: &Ctx, opt: &SchemaOption) -> gtk::Widget {
    let Ok(key) = KeyPath::parse(&opt.path) else {
        return adw::ActionRow::builder().title(&opt.path).build().upcast();
    };
    let cur = current(ctx, &key);
    let title = humanize(key.segments().last().map_or("", String::as_str));
    let default = opt.default.as_ref();

    let row: gtk::Widget = match (opt.kind.as_str(), opt.values.is_empty()) {
        ("bool", _) => {
            let r = adw::SwitchRow::builder().title(&title).build();
            let on = cur
                .value
                .as_ref()
                .and_then(Value::as_bool)
                .or_else(|| default.and_then(serde_json::Value::as_bool))
                .unwrap_or(false);
            r.set_active(on);
            let (c, k) = (ctx.clone(), key.clone());
            r.connect_active_notify(move |r| c.set(&k, r.is_active()));
            r.upcast()
        }
        ("int" | "float", _) => {
            let int = opt.kind == "int";
            let min = opt.min.unwrap_or(-1_000_000.0);
            let max = opt.max.unwrap_or(1_000_000.0);
            let step = if int {
                1.0
            } else if max - min <= 2.0 {
                0.01
            } else {
                0.05
            };
            let r = adw::SpinRow::with_range(min, max, step);
            r.set_title(&title);
            r.set_digits(if int { 0 } else { 2 });
            let v = cur
                .value
                .as_ref()
                .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
                .or_else(|| default.and_then(serde_json::Value::as_f64))
                .unwrap_or(min.max(0.0).min(max));
            r.set_value(v);
            let (c, k) = (ctx.clone(), key.clone());
            r.connect_value_notify(move |r| {
                if int {
                    c.set(&k, r.value().round() as i64);
                } else {
                    c.set(&k, (r.value() * 100.0).round() / 100.0);
                }
            });
            r.upcast()
        }
        ("string", false) => {
            let mut values: Vec<String> = opt.values.clone();
            let now = cur
                .value
                .as_ref()
                .and_then(Value::as_str)
                .map(str::to_owned)
                .or_else(|| default.and_then(|d| d.as_str().map(str::to_owned)));
            if let Some(n) = &now {
                if !values.contains(n) {
                    values.push(n.clone());
                }
            }
            let labels: Vec<String> = values.iter().map(|v| humanize(v)).collect();
            let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
            let r = adw::ComboRow::builder().title(&title).build();
            r.set_model(Some(&gtk::StringList::new(&label_refs)));
            if let Some(i) = now.and_then(|n| values.iter().position(|v| *v == n)) {
                r.set_selected(i as u32);
            }
            let (c, k) = (ctx.clone(), key.clone());
            r.connect_selected_notify(move |r| {
                if let Some(v) = values.get(r.selected() as usize) {
                    c.set(&k, v.as_str());
                }
            });
            r.upcast()
        }
        ("color", _) => {
            let r = adw::ActionRow::builder().title(&title).build();
            let button =
                gtk::ColorDialogButton::new(Some(gtk::ColorDialog::builder().with_alpha(true).build()));
            button.set_valign(gtk::Align::Center);
            let text = cur
                .value
                .as_ref()
                .and_then(Value::as_str)
                .map(str::to_owned)
                .or_else(|| default.and_then(|d| d.as_str().map(str::to_owned)));
            if let Some(rgba) = text.as_deref().and_then(|t| gtk::gdk::RGBA::parse(t).ok()) {
                button.set_rgba(&rgba);
            }
            let (c, k) = (ctx.clone(), key.clone());
            button.connect_rgba_notify(move |b| c.set(&k, rgba_hex(&b.rgba())));
            r.add_suffix(&button);
            r.upcast()
        }
        ("string", true) => {
            let r = adw::EntryRow::builder()
                .title(&title)
                .show_apply_button(true)
                .build();
            let text = cur
                .value
                .as_ref()
                .and_then(Value::as_str)
                .map(str::to_owned)
                .or_else(|| default.and_then(|d| d.as_str().map(str::to_owned)))
                .unwrap_or_default();
            r.set_text(&text);
            let (c, k) = (ctx.clone(), key.clone());
            r.connect_apply(move |r| c.set(&k, r.text().as_str()));
            r.upcast()
        }
        // Arrays and mixed types: edit the TOML value itself.
        _ => {
            let r = adw::EntryRow::builder()
                .title(format!("{title} (TOML value)"))
                .show_apply_button(true)
                .build();
            let text = cur
                .value
                .as_ref()
                .map(|v| v.to_string().trim().to_owned())
                .or_else(|| default.map(|d| d.to_string()))
                .unwrap_or_default();
            r.set_text(&text);
            let (c, k) = (ctx.clone(), key.clone());
            r.connect_apply(move |r| match r.text().parse::<Value>() {
                Ok(v) => c.set(&k, v),
                Err(_) => (c.toast)("That isn't a valid TOML value"),
            });
            r.upcast()
        }
    };

    decorate(ctx, &row, &key, &cur);
    row
}

/// Add the "from Noctalia" note and the reset button.
fn decorate(ctx: &Ctx, row: &gtk::Widget, key: &KeyPath, cur: &Current) {
    row.set_tooltip_text(Some(&key.to_string()));
    if cur.from_noctalia {
        if let Some(r) = row.downcast_ref::<adw::ActionRow>() {
            r.set_subtitle("Set by Noctalia. Change it to override.");
        }
    }
    if !cur.user_set {
        return;
    }
    let reset = gtk::Button::builder()
        .icon_name("edit-undo-symbolic")
        .tooltip_text("Reset to default (remove from your config)")
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    let (c, k) = (ctx.clone(), key.clone());
    reset.connect_clicked(move |_| {
        c.apply(|s| s.unset(&k).map(|_| ()));
        let refresh = c.refresh.clone();
        gtk::glib::idle_add_local_once(move || refresh());
    });
    if let Some(r) = row.downcast_ref::<adw::ActionRow>() {
        r.add_suffix(&reset);
    } else if let Some(r) = row.downcast_ref::<adw::EntryRow>() {
        r.add_suffix(&reset);
    }
}

/// Umbriel writes colours as `#RRGGBBAA`.
pub fn rgba_hex(c: &gtk::gdk::RGBA) -> String {
    let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02X}{:02X}{:02X}{:02X}",
        b(c.red()),
        b(c.green()),
        b(c.blue()),
        b(c.alpha())
    )
}
