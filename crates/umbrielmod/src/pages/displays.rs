//! Displays: an arrangement area to drag monitors into place, then one
//! group per monitor, connected or configured, with every
//! `output.<name>.*` setting from the schema.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use umbriel_config::toml_edit::{Array, Item, Value};
use umbriel_config::{KeyPath, SchemaOption};

use crate::rows::{self, Ctx};

struct Monitor {
    name: String,
    description: String,
    connected: bool,
    /// Pixel size reported by Umbriel, if any.
    size: Option<(f64, f64)>,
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
                let num = |v: Option<&serde_json::Value>| v.and_then(serde_json::Value::as_f64);
                let mode = o.get("current_mode").or_else(|| o.get("mode"));
                let size = num(o.get("width"))
                    .zip(num(o.get("height")))
                    .or_else(|| mode.and_then(|m| num(m.get("width")).zip(num(m.get("height")))));
                out.push(Monitor {
                    name: name.to_owned(),
                    description,
                    connected: true,
                    size,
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
                        size: None,
                    });
                }
            }
        }
    }
    (out, error)
}

pub fn build(ctx: &Ctx, page: &crate::card::Page) {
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

    if let Some(area) = arrangement(ctx, &list) {
        let g = adw::PreferencesGroup::builder()
            .title("Arrangement")
            .description("Drag the displays to match where they sit on your desk. Edges snap together.")
            .build();
        g.add(&area);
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

/// A monitor's place in the layout, in logical pixels.
#[derive(Clone, Debug, PartialEq)]
struct Place {
    name: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// Logical size from a mode such as `2560x1440@60`, the scale and the
/// rotation.
fn logical_size(mode: Option<&str>, reported: Option<(f64, f64)>, scale: f64, transform: &str) -> (f64, f64) {
    let from_mode = mode.and_then(|m| {
        let (w, rest) = m.split_once('x')?;
        let h = rest.split('@').next()?;
        Some((w.trim().parse::<f64>().ok()?, h.trim().parse::<f64>().ok()?))
    });
    let (w, h) = from_mode.or(reported).unwrap_or((1920.0, 1080.0));
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let (w, h) = (w / scale, h / scale);
    if transform.contains("90") || transform.contains("270") {
        (h, w)
    } else {
        (w, h)
    }
}

/// Move `p` so its edges meet nearby edges of the others.
fn snap(p: &mut Place, others: &[Place], dist: f64) {
    let mut best_x: Option<(f64, f64)> = None;
    let mut best_y: Option<(f64, f64)> = None;
    let consider = |best: &mut Option<(f64, f64)>, from: f64, to: f64| {
        let d = (from - to).abs();
        if d < dist && best.map_or(true, |(bd, _)| d < bd) {
            *best = Some((d, to - from));
        }
    };
    for o in others {
        for (from, to) in [
            (p.x, o.x + o.w),
            (p.x + p.w, o.x),
            (p.x, o.x),
            (p.x + p.w, o.x + o.w),
        ] {
            consider(&mut best_x, from, to);
        }
        for (from, to) in [
            (p.y, o.y + o.h),
            (p.y + p.h, o.y),
            (p.y, o.y),
            (p.y + p.h, o.y + o.h),
        ] {
            consider(&mut best_y, from, to);
        }
    }
    if let Some((_, dx)) = best_x {
        p.x += dx;
    }
    if let Some((_, dy)) = best_y {
        p.y += dy;
    }
}

fn places(ctx: &Ctx, list: &[Monitor]) -> Vec<Place> {
    let st = ctx.state.borrow();
    let get = |name: &str, key: &str| {
        st.set
            .get(&KeyPath::from_segments(["output", name, key]))
            .and_then(|(i, _)| i.as_value().cloned())
    };
    let mut out: Vec<Place> = Vec::new();
    for m in list {
        if get(&m.name, "enabled").and_then(|v| v.as_bool()) == Some(false) || !m.connected {
            continue;
        }
        let scale = get(&m.name, "scale")
            .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
            .unwrap_or(1.0);
        let mode = get(&m.name, "mode").and_then(|v| v.as_str().map(str::to_owned));
        let transform = get(&m.name, "transform")
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        let (w, h) = logical_size(mode.as_deref(), m.size, scale, &transform);
        let pos = get(&m.name, "position").and_then(|v| {
            let a = v.as_array()?;
            let n = |i: usize| {
                a.get(i)
                    .and_then(|x| x.as_integer().map(|i| i as f64).or_else(|| x.as_float()))
            };
            Some((n(0)?, n(1)?))
        });
        // Without a position Umbriel places monitors left to right.
        let (x, y) = pos.unwrap_or_else(|| (out.iter().map(|p| p.x + p.w).fold(0.0, f64::max), 0.0));
        out.push(Place {
            name: m.name.clone(),
            x,
            y,
            w,
            h,
        });
    }
    out
}

const AREA_W: f64 = 640.0;
const AREA_H: f64 = 200.0;

/// The drag-to-arrange area, for two or more connected displays.
fn arrangement(ctx: &Ctx, list: &[Monitor]) -> Option<gtk::Widget> {
    let start = places(ctx, list);
    if start.len() < 2 {
        return None;
    }
    let (min_x, min_y) = start
        .iter()
        .fold((f64::MAX, f64::MAX), |(a, b), p| (a.min(p.x), b.min(p.y)));
    let (max_x, max_y) = start.iter().fold((f64::MIN, f64::MIN), |(a, b), p| {
        (a.max(p.x + p.w), b.max(p.y + p.h))
    });
    // Leave room around the layout to drag into.
    let (bw, bh) = ((max_x - min_x) * 1.3, (max_y - min_y) * 1.5);
    let scale = (AREA_W / bw).min(AREA_H / bh);
    let ox = (AREA_W - (max_x - min_x) * scale) / 2.0 - min_x * scale;
    let oy = (AREA_H - (max_y - min_y) * scale) / 2.0 - min_y * scale;

    let fixed = gtk::Fixed::builder()
        .width_request(AREA_W as i32)
        .height_request(AREA_H as i32)
        .halign(gtk::Align::Center)
        .overflow(gtk::Overflow::Hidden)
        .build();
    let state = Rc::new(RefCell::new(start.clone()));
    for (i, p) in start.iter().enumerate() {
        let tile = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .valign(gtk::Align::Center)
            .halign(gtk::Align::Center)
            .width_request((p.w * scale) as i32)
            .height_request((p.h * scale) as i32)
            .css_classes(["um-monitor"])
            .tooltip_text(format!("{}: drag to move", p.name))
            .cursor(&gtk::gdk::Cursor::from_name("grab", None).expect("cursor"))
            .build();
        let inner = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .vexpand(true)
            .valign(gtk::Align::Center)
            .build();
        inner.append(
            &gtk::Label::builder()
                .label(&p.name)
                .css_classes(["um-monitor-name"])
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build(),
        );
        inner.append(
            &gtk::Label::builder()
                .label(format!("{} × {}", p.w.round(), p.h.round()))
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build(),
        );
        tile.append(&inner);
        fixed.put(&tile, ox + p.x * scale, oy + p.y * scale);

        let drag = gtk::GestureDrag::new();
        let origin = Rc::new(std::cell::Cell::new((p.x, p.y)));
        {
            let (state, origin, tile) = (state.clone(), origin.clone(), tile.clone());
            drag.connect_drag_begin(move |_, _, _| {
                let p = &state.borrow()[i];
                origin.set((p.x, p.y));
                tile.add_css_class("um-dragging");
            });
        }
        {
            let (state, origin, fixed, tile) = (state.clone(), origin.clone(), fixed.clone(), tile.clone());
            drag.connect_drag_update(move |_, dx, dy| {
                let mut all = state.borrow_mut();
                let (x0, y0) = origin.get();
                let mut p = all[i].clone();
                p.x = x0 + dx / scale;
                p.y = y0 + dy / scale;
                let others: Vec<Place> = all
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, o)| o.clone())
                    .collect();
                snap(&mut p, &others, 12.0 / scale);
                fixed.move_(&tile, ox + p.x * scale, oy + p.y * scale);
                all[i] = p;
            });
        }
        {
            let (state, tile, ctx) = (state.clone(), tile.clone(), ctx.clone());
            drag.connect_drag_end(move |_, _, _| {
                tile.remove_css_class("um-dragging");
                let p = state.borrow()[i].clone();
                if (p.x, p.y) == origin.get() {
                    return;
                }
                let key = KeyPath::from_segments(["output", p.name.as_str(), "position"]);
                let mut a = Array::new();
                a.push(p.x.round() as i64);
                a.push(p.y.round() as i64);
                ctx.apply_and_refresh(move |s| s.set(&key, Value::Array(a)).map(|_| ()));
            });
        }
        tile.add_controller(drag);
    }
    let frame = gtk::Box::builder()
        .css_classes(["um-arrange"])
        .height_request(AREA_H as i32)
        .vexpand(false)
        .valign(gtk::Align::Start)
        .margin_top(6)
        .margin_bottom(6)
        .build();
    frame.append(&fixed);
    fixed.set_hexpand(true);
    Some(frame.upcast())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(x: f64, y: f64) -> Place {
        Place {
            name: String::new(),
            x,
            y,
            w: 100.0,
            h: 50.0,
        }
    }

    #[test]
    fn snaps_to_the_nearest_edge() {
        let mut p = place(105.0, 3.0);
        snap(&mut p, &[place(0.0, 0.0)], 10.0);
        assert_eq!((p.x, p.y), (100.0, 0.0));
        let mut far = place(300.0, 200.0);
        snap(&mut far, &[place(0.0, 0.0)], 10.0);
        assert_eq!((far.x, far.y), (300.0, 200.0));
    }

    #[test]
    fn sizes_follow_mode_scale_and_rotation() {
        assert_eq!(
            logical_size(Some("2560x1440@60"), None, 2.0, "normal"),
            (1280.0, 720.0)
        );
        assert_eq!(
            logical_size(None, Some((1920.0, 1080.0)), 1.0, "90"),
            (1080.0, 1920.0)
        );
        assert_eq!(logical_size(None, None, 1.0, ""), (1920.0, 1080.0));
    }
}
