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

/// Whether the user's own config sets this option.
pub fn is_overridden(ctx: &Ctx, opt: &SchemaOption) -> bool {
    KeyPath::parse(&opt.path).is_ok_and(|k| current(ctx, &k).user_set)
}

/// The "Override" badge and "Reset" button, shown while the user's config
/// sets the option, and the accent bar of an unsaved change. The badge and
/// button keep their space while hidden, so a row never changes height or
/// shifts its control when they appear.
#[derive(Clone)]
pub struct Marks {
    row: adw::ActionRow,
    slot: gtk::Box,
    badge: gtk::Label,
    unsaved: gtk::Label,
    reset: gtk::Button,
}

impl Marks {
    pub fn update(&self, ctx: &Ctx, key: &KeyPath) {
        let on = current(ctx, key).user_set;
        for w in [self.badge.upcast_ref::<gtk::Widget>(), self.reset.upcast_ref()] {
            w.set_opacity(if on { 1.0 } else { 0.0 });
            w.set_can_target(on);
            w.set_can_focus(on);
        }

        // Unsaved shows in words as well as the accent bar, so it doesn't
        // rely on colour alone; it replaces the Override badge meanwhile.
        let unsaved = ctx.state.borrow().is_unsaved(key);
        self.slot
            .update_state(&[gtk::accessible::State::Hidden(!on && !unsaved)]);
        self.unsaved.set_visible(unsaved);
        self.badge.set_visible(!unsaved);
        if unsaved {
            self.row.add_css_class("um-changed");
        } else {
            self.row.remove_css_class("um-changed");
        }
    }
}

/// Text shown in an empty text field: what an empty value means.
fn placeholder(path: &str, default: Option<&serde_json::Value>) -> String {
    match path {
        "input.keyboard.layout" => return "System keymap".to_owned(),
        p if p.starts_with("events.") => return "Nothing runs".to_owned(),
        _ => {}
    }
    match default.and_then(serde_json::Value::as_str) {
        Some(d) if !d.is_empty() => format!("Default: {d}"),
        _ => "Not set".to_owned(),
    }
}

/// A row for `key` with the "Override" badge and "Reset" button. Call
/// `update` on the returned marks after changing the value.
pub fn marked_row(ctx: &Ctx, key: &KeyPath, title: &str, subtitle: &str) -> (adw::ActionRow, Marks) {
    let row = adw::ActionRow::builder().title(title).build();
    if !subtitle.is_empty() {
        row.set_subtitle(subtitle);
    }
    let slot = gtk::Box::builder()
        .spacing(4)
        .valign(gtk::Align::Center)
        .css_classes(["um-mark-slot"])
        .build();
    let marks = Marks {
        row: row.clone(),
        slot: slot.clone(),
        badge: gtk::Label::builder()
            .label("Override")
            .valign(gtk::Align::Center)
            .css_classes(["um-badge"])
            .tooltip_text("Set in your config")
            .build(),
        unsaved: gtk::Label::builder()
            .label("Unsaved")
            .valign(gtk::Align::Center)
            .css_classes(["um-badge", "um-badge-unsaved"])
            .tooltip_text("Changed, not saved yet")
            .visible(false)
            .build(),
        reset: gtk::Button::builder()
            .icon_name("um-arrow-back-up-symbolic")
            .valign(gtk::Align::Center)
            .css_classes(["flat", "um-reset"])
            .tooltip_text("Reset to default: remove from your config")
            .build(),
    };
    marks
        .reset
        .update_property(&[gtk::accessible::Property::Label(&format!(
            "Reset {title} to default"
        ))]);
    slot.append(&marks.badge);
    slot.append(&marks.unsaved);
    slot.append(&marks.reset);
    row.add_suffix(&slot);
    marks.update(ctx, key);
    {
        let (c, k) = (ctx.clone(), key.clone());
        marks
            .reset
            .connect_clicked(move |_| c.apply_and_refresh(|s| s.unset(&k).map(|_| ())));
    }
    (row, marks)
}

/// Unit shown after a number, guessed from the key name.
fn unit(key: &str) -> &'static str {
    const PX: &[&str] = &[
        "width",
        "radius",
        "gap",
        "gaps",
        "margin",
        "offset",
        "thickness",
        "size",
    ];
    if key.ends_with("_ms") || key.contains("duration") {
        " ms"
    } else if PX.iter().any(|w| key.split('_').any(|p| p == *w)) {
        " px"
    } else {
        ""
    }
}

fn format_number(v: f64, int: bool, unit: &str) -> String {
    if int {
        format!("{}{unit}", v.round() as i64)
    } else {
        let s = format!("{v:.2}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        format!("{s}{unit}")
    }
}

fn parse_number(text: &str) -> Option<f64> {
    let t = text.trim();
    let end = t
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))
        .unwrap_or(t.len());
    t[..end].parse().ok()
}

/// A row's title: the key's last part, or for `layout.mode` and the like,
/// the last two, since "Mode" alone reads like the display mode.
pub fn title(key: &KeyPath) -> String {
    match key.segments() {
        [.., parent, leaf] if leaf == "mode" && parent == "layout" => "Layout mode".to_owned(),
        [.., leaf] => humanize(leaf),
        [] => String::new(),
    }
}

pub fn build(ctx: &Ctx, opt: &SchemaOption) -> gtk::Widget {
    let Ok(key) = KeyPath::parse(&opt.path) else {
        return adw::ActionRow::builder().title(&opt.path).build().upcast();
    };
    let cur = current(ctx, &key);
    let leaf = key.segments().last().map_or("", String::as_str).to_owned();
    let default = opt.default.as_ref();

    let mut subtitle = crate::descriptions::get(&opt.path).unwrap_or("").to_owned();
    if cur.from_noctalia {
        if !subtitle.is_empty() {
            subtitle.push_str(". ");
        }
        subtitle.push_str("Set by Noctalia; change it to override");
    }
    let (row, marks) = marked_row(ctx, &key, &title(&key), &subtitle);
    // Set a value and update the badge.
    let setter = {
        let (c, k, m) = (ctx.clone(), key.clone(), marks.clone());
        Rc::new(move |v: Value| {
            c.set(&k, v);
            m.update(&c, &k);
        })
    };

    let str_value = || {
        cur.value
            .as_ref()
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| default.and_then(|d| d.as_str().map(str::to_owned)))
    };

    match (opt.kind.as_str(), opt.values.is_empty()) {
        ("bool", _) => {
            let on = cur
                .value
                .as_ref()
                .and_then(Value::as_bool)
                .or_else(|| default.and_then(serde_json::Value::as_bool))
                .unwrap_or(false);
            let sw = gtk::Switch::builder()
                .active(on)
                .valign(gtk::Align::Center)
                .build();
            let set = setter.clone();
            sw.connect_active_notify(move |sw| set(sw.is_active().into()));
            row.add_suffix(&sw);
            row.set_activatable_widget(Some(&sw));
        }
        ("int" | "float", _) => {
            let int = opt.kind == "int";
            let min = opt.min.unwrap_or(-1_000_000.0);
            let max = opt.max.unwrap_or(1_000_000.0);
            let v = cur
                .value
                .as_ref()
                .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
                .or_else(|| default.and_then(serde_json::Value::as_f64))
                .unwrap_or(min.max(0.0).min(max));
            let to_value = move |v: f64| -> Value {
                if int {
                    (v.round() as i64).into()
                } else {
                    ((v * 100.0).round() / 100.0).into()
                }
            };
            if !int && opt.min.is_some() && opt.max.is_some() && max - min <= 1.0 + f64::EPSILON {
                let percent = leaf.contains("opacity") && min >= 0.0 && max <= 1.0;
                row.add_suffix(&slider(min, max, v, percent, setter.clone(), to_value));
            } else {
                let step = if int {
                    1.0
                } else if max - min <= 2.0 {
                    0.01
                } else {
                    0.05
                };
                row.add_suffix(&stepper(
                    min,
                    max,
                    step,
                    v,
                    int,
                    unit(&leaf),
                    setter.clone(),
                    to_value,
                ));
            }
        }
        ("string" | "enum", false) => {
            // `None` is "not set": an option without a default inherits
            // its value from elsewhere, so it gets an entry that removes it.
            let inherit = default.map_or(true, serde_json::Value::is_null);
            let mut values: Vec<Option<String>> = Vec::new();
            if inherit {
                values.push(None);
            }
            values.extend(opt.values.iter().cloned().map(Some));
            let now = cur
                .value
                .as_ref()
                .and_then(Value::as_str)
                .map(str::to_owned)
                .or_else(|| default.and_then(|d| d.as_str().map(str::to_owned)));
            if let Some(n) = &now {
                if !values.iter().any(|v| v.as_deref() == Some(n.as_str())) {
                    values.push(Some(n.clone()));
                }
            }
            let default_str = default.and_then(serde_json::Value::as_str);
            let selected = values.iter().position(|v| *v == now).unwrap_or(0);
            let unset_label = if opt.path.starts_with("output.") {
                "Inherit"
            } else {
                "Not set"
            };
            if values.len() <= 4 && !inherit && !opt.path.starts_with("output.") {
                let seg = gtk::Box::builder()
                    .valign(gtk::Align::Center)
                    .css_classes(["linked", "um-segmented"])
                    .build();
                let mut first: Option<gtk::ToggleButton> = None;
                for (i, v) in values.iter().enumerate() {
                    let Some(v) = v.clone() else { continue };
                    let b = gtk::ToggleButton::builder()
                        .label(crate::choices::label(&opt.path, &v))
                        .active(i == selected)
                        .build();
                    if let Some(f) = &first {
                        b.set_group(Some(f));
                    } else {
                        first = Some(b.clone());
                    }
                    let set = setter.clone();
                    b.connect_toggled(move |b| {
                        if b.is_active() {
                            set(v.as_str().into());
                        }
                    });
                    seg.append(&b);
                }
                row.add_suffix(&seg);
            } else {
                let items: Vec<crate::choices::Choice> = values
                    .iter()
                    .map(|v| match v {
                        Some(v) => crate::choices::Choice {
                            label: crate::choices::label(&opt.path, v),
                            is_default: Some(v.as_str()) == default_str,
                        },
                        None => crate::choices::Choice {
                            label: unset_label.to_owned(),
                            is_default: true,
                        },
                    })
                    .collect();
                let dd = crate::choices::dropdown(&items, selected, &row.title());
                let (set, c, k, m) = (setter.clone(), ctx.clone(), key.clone(), marks.clone());
                dd.connect_selected_notify(move |d| match values.get(d.selected() as usize) {
                    Some(Some(v)) => set(v.as_str().into()),
                    Some(None) => {
                        c.apply(|s| s.unset(&k).map(|_| ()));
                        m.update(&c, &k);
                    }
                    None => {}
                });
                row.add_suffix(&dd);
                row.set_activatable_widget(Some(&dd));
            }
        }
        ("color", _) => {
            let button =
                gtk::ColorDialogButton::new(Some(gtk::ColorDialog::builder().with_alpha(true).build()));
            button.set_valign(gtk::Align::Center);
            if let Some(rgba) = str_value().and_then(|t| gtk::gdk::RGBA::parse(t.as_str()).ok()) {
                button.set_rgba(&rgba);
            }
            let set = setter.clone();
            button.connect_rgba_notify(move |b| set(rgba_hex(&b.rgba()).into()));
            row.add_suffix(&button);
        }
        ("string", true) => {
            let set = setter.clone();
            let entry = text_entry(&str_value().unwrap_or_default(), move |t| {
                set(t.into());
                Ok(())
            });
            entry.set_placeholder_text(Some(&placeholder(&opt.path, default)));
            row.add_suffix(&entry);
        }
        // Arrays and mixed types: edit the TOML value itself.
        _ => {
            row.set_title(&format!("{} (TOML value)", title(&key)));
            let text = cur
                .value
                .as_ref()
                .map(|v| v.to_string().trim().to_owned())
                .or_else(|| default.map(|d| d.to_string()))
                .unwrap_or_default();
            let (set, toast) = (setter.clone(), ctx.toast.clone());
            let entry = text_entry(&text, move |t| match t.parse::<Value>() {
                Ok(v) => {
                    set(v);
                    Ok(())
                }
                Err(_) => {
                    toast("That isn't a valid TOML value");
                    Err(())
                }
            });
            row.add_suffix(&entry);
        }
    }
    row.upcast()
}

/// An entry that applies on Enter or when it loses focus. A failed apply
/// marks it with the `error` class.
pub(crate) fn text_entry(text: &str, apply: impl Fn(&str) -> Result<(), ()> + 'static) -> gtk::Entry {
    let entry = gtk::Entry::builder()
        .text(text)
        .width_chars(22)
        .css_classes(["um-text"])
        .valign(gtk::Align::Center)
        .build();
    let last = Rc::new(RefCell::new(text.to_owned()));
    let apply = Rc::new(move |e: &gtk::Entry| {
        let t = e.text().to_string();
        if *last.borrow() == t {
            return;
        }
        match apply(&t) {
            Ok(()) => {
                e.remove_css_class("error");
                last.replace(t);
            }
            Err(()) => e.add_css_class("error"),
        }
    });
    let a = apply.clone();
    entry.connect_activate(move |e| a(e));
    let focus = gtk::EventControllerFocus::new();
    let e = entry.clone();
    focus.connect_leave(move |_| apply(&e));
    entry.add_controller(focus);
    entry
}

/// `[ − | 3 px | + ]`; the middle can be typed into.
#[allow(clippy::too_many_arguments)]
pub(crate) fn stepper(
    min: f64,
    max: f64,
    step: f64,
    value: f64,
    int: bool,
    unit: &'static str,
    set: Rc<dyn Fn(Value)>,
    to_value: impl Fn(f64) -> Value + 'static,
) -> gtk::Box {
    let b = gtk::Box::builder()
        .valign(gtk::Align::Center)
        .css_classes(["linked", "um-segmented"])
        .build();
    let less = gtk::Button::builder().label("−").tooltip_text("Less").build();
    let more = gtk::Button::builder().label("+").tooltip_text("More").build();
    let entry = gtk::Entry::builder()
        .text(format_number(value, int, unit))
        .width_chars(6)
        .max_width_chars(8)
        .xalign(0.5)
        .build();
    b.append(&less);
    b.append(&entry);
    b.append(&more);

    let v = Rc::new(std::cell::Cell::new(value));
    let commit = {
        let (v, entry, less, more) = (v.clone(), entry.clone(), less.clone(), more.clone());
        Rc::new(move |n: f64| {
            let n = n.clamp(min, max);
            let n = if int {
                n.round()
            } else {
                (n * 100.0).round() / 100.0
            };
            entry.set_text(&format_number(n, int, unit));
            less.set_sensitive(n > min);
            more.set_sensitive(n < max);
            if (n - v.get()).abs() > f64::EPSILON {
                v.set(n);
                set(to_value(n));
            }
        })
    };
    less.set_sensitive(value > min);
    more.set_sensitive(value < max);
    {
        let (c, v) = (commit.clone(), v.clone());
        less.connect_clicked(move |_| c(v.get() - step));
    }
    {
        let (c, v) = (commit.clone(), v.clone());
        more.connect_clicked(move |_| c(v.get() + step));
    }
    let from_text = {
        let (c, v) = (commit.clone(), v.clone());
        Rc::new(move |e: &gtk::Entry| match parse_number(&e.text()) {
            Some(n) => c(n),
            None => e.set_text(&format_number(v.get(), int, unit)),
        })
    };
    let f = from_text.clone();
    entry.connect_activate(move |e| f(e));
    let focus = gtk::EventControllerFocus::new();
    let e = entry.clone();
    focus.connect_leave(move |_| from_text(&e));
    entry.add_controller(focus);
    b
}

/// A slider with its value beside it, for 0–1 style ranges. Saves the value
/// once dragging pauses, so one drag is one undo step.
fn slider(
    min: f64,
    max: f64,
    value: f64,
    percent: bool,
    set: Rc<dyn Fn(Value)>,
    to_value: impl Fn(f64) -> Value + 'static,
) -> gtk::Box {
    let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, min, max, 0.01);
    scale.set_value(value);
    scale.set_width_request(150);
    scale.set_draw_value(false);
    scale.set_valign(gtk::Align::Center);
    let show = move |n: f64| {
        if percent {
            format!("{}%", (n * 100.0).round() as i64)
        } else {
            format_number(n, false, "")
        }
    };
    let label = gtk::Label::builder()
        .label(show(value))
        .xalign(1.0)
        .css_classes(["um-value"])
        .build();
    let pending: Rc<RefCell<Option<gtk::glib::SourceId>>> = Rc::default();
    let to_value = Rc::new(to_value);
    let l = label.clone();
    scale.connect_value_changed(move |s| {
        let n = s.value();
        l.set_label(&show(n));
        if let Some(id) = pending.borrow_mut().take() {
            id.remove();
        }
        let (set, tv, p) = (set.clone(), to_value.clone(), pending.clone());
        let id = gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(300), move || {
            p.borrow_mut().take();
            set(tv(n));
        });
        pending.borrow_mut().replace(id);
    });
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    b.set_valign(gtk::Align::Center);
    b.append(&scale);
    b.append(&label);
    b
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
