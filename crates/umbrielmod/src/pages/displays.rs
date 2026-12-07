//! Displays: an arrangement area to drag monitors into place, then one
//! group per monitor, connected or configured, with every
//! `output.<name>.*` setting from the schema.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use umbriel_config::toml_edit::{Array, Item, Value};
use umbriel_config::{KeyPath, SchemaOption};

use crate::modes::{self, Mode, Setting};
use crate::rows::{self, Ctx};

struct Monitor {
    name: String,
    description: String,
    connected: bool,
    /// Pixel size reported by Umbriel, if any.
    size: Option<(f64, f64)>,
    /// Modes the monitor advertises.
    modes: Vec<Mode>,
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
            // A bare list, or wrapped as the IPC reply is.
            let list = json
                .as_array()
                .cloned()
                .or_else(|| {
                    ["outputs", "ok"]
                        .iter()
                        .find_map(|k| json.get(k).and_then(|o| o.as_array().cloned()))
                })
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
                let modes = modes::parse(&o);
                let size = num(o.get("width"))
                    .zip(num(o.get("height")))
                    .or_else(|| mode.and_then(|m| num(m.get("width")).zip(num(m.get("height")))))
                    .or_else(|| {
                        modes
                            .iter()
                            .find(|m| m.current)
                            .map(|m| (f64::from(m.width), f64::from(m.height)))
                    });
                out.push(Monitor {
                    name: name.to_owned(),
                    description,
                    connected: true,
                    size,
                    modes,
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
                        modes: Vec::new(),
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
            let is_mode = is_mode_option(&o.path);
            let leaf = o
                .path
                .strip_prefix("output.<name>.")
                .unwrap_or_default()
                .to_owned();
            let mut o = o.clone();
            o.path = o.path.replacen("<name>", &quote(&m.name), 1);
            if is_mode && !m.modes.is_empty() {
                for row in mode_rows(ctx, &m.name, &m.modes, &o) {
                    g.add(&row);
                }
                continue;
            }
            if let Some(special) = super::output_rows::build(ctx, &o, &leaf) {
                for row in special {
                    g.add(&row);
                }
                continue;
            }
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

/// Whether a schema path is the display mode itself, and not a nested
/// setting that also ends in `mode`.
fn is_mode_option(path: &str) -> bool {
    path == "output.<name>.mode"
}

/// One entry of the refresh rate menu.
#[derive(Clone, Debug, PartialEq)]
enum Rate {
    /// No rate in the config: Umbriel picks one for the resolution.
    Auto,
    Mhz(u32),
}

/// Resolution and refresh rate menus for `output.<name>.mode`, filled from
/// the modes the monitor advertises. The refresh menu lists only the rates
/// of the chosen resolution.
fn mode_rows(ctx: &Ctx, name: &str, list: &[Mode], opt: &SchemaOption) -> Vec<gtk::Widget> {
    let key = KeyPath::from_segments(["output", name, "mode"]);
    let value = ctx
        .state
        .borrow()
        .set
        .get(&key)
        .and_then(|(i, _)| i.as_value().and_then(|v| v.as_str().map(str::to_owned)))
        .or_else(|| opt.default.as_ref().and_then(|d| d.as_str().map(str::to_owned)))
        .unwrap_or_else(|| "preferred".to_owned());
    let setting = modes::parse_setting(&value);
    let resolutions = modes::resolutions(list);
    let preferred_res = list.iter().find(|m| m.preferred).map(|m| (m.width, m.height));

    // Resolution menu: the keywords, then every resolution, then the
    // current value if it is neither.
    let mut res_labels: Vec<String> = Vec::new();
    let mut res_values: Vec<Option<Setting>> = Vec::new();
    for (k, label) in modes::KEYWORDS {
        let label = match modes::resolve_keyword(list, k) {
            Some(m) => format!(
                "{label} ({} at {})",
                modes::res_label((m.width, m.height)),
                modes::hz_label(m.refresh_mhz)
            ),
            None => (*label).to_owned(),
        };
        res_labels.push(label);
        res_values.push(Some(Setting::Keyword((*k).to_owned())));
    }
    for r in &resolutions {
        let mut label = modes::res_label(*r);
        if Some(*r) == preferred_res {
            label.push_str("  (native)");
        }
        res_labels.push(label);
        res_values.push(Some(Setting::Exact { res: *r, hz: None }));
    }
    let selected = match &setting {
        Setting::Keyword(k) => res_values
            .iter()
            .position(|v| matches!(v, Some(Setting::Keyword(x)) if x == k)),
        Setting::Exact { res, .. } => res_values
            .iter()
            .position(|v| matches!(v, Some(Setting::Exact { res: x, .. }) if x == res)),
        Setting::Other(_) => None,
    };
    let selected = selected.unwrap_or_else(|| {
        res_labels.push(format!("{value} (not offered by this display)"));
        res_values.push(None);
        res_values.len() - 1
    });

    // Refresh menu for the chosen resolution.
    let (rate_labels, rate_values, rate_selected): (Vec<String>, Vec<Rate>, usize) = match &setting {
        Setting::Exact { res, hz } if resolutions.contains(res) => {
            let rates = modes::rates(list, *res);
            let mut labels = vec!["Automatic".to_owned()];
            let mut values = vec![Rate::Auto];
            for r in &rates {
                labels.push(modes::hz_label(*r));
                values.push(Rate::Mhz(*r));
            }
            let sel = match hz {
                None => 0,
                Some(hz) => match modes::closest_rate(&rates, *hz) {
                    Some(r) => values.iter().position(|v| *v == Rate::Mhz(r)).unwrap_or(0),
                    None => {
                        labels.push(format!("{hz} Hz (not offered)"));
                        values.push(Rate::Auto);
                        values.len() - 1
                    }
                },
            };
            (labels, values, sel)
        }
        Setting::Keyword(k) => {
            let label = modes::resolve_keyword(list, k)
                .map_or_else(|| "Automatic".to_owned(), |m| modes::hz_label(m.refresh_mhz));
            (vec![label], vec![Rate::Auto], 0)
        }
        _ => (vec!["Automatic".to_owned()], vec![Rate::Auto], 0),
    };
    let rate_fixed = rate_values.len() <= 1;

    let (res_row, marks) = rows::marked_row(
        ctx,
        &key,
        "Resolution",
        crate::descriptions::get("output.<name>.mode").unwrap_or("Size of the picture in pixels"),
    );
    let refs: Vec<&str> = res_labels.iter().map(String::as_str).collect();
    let res_dd = gtk::DropDown::from_strings(&refs);
    res_dd.set_valign(gtk::Align::Center);
    res_dd.set_selected(selected as u32);
    res_dd.update_property(&[gtk::accessible::Property::Label(&format!("Resolution of {name}"))]);
    res_row.add_suffix(&res_dd);
    res_row.set_activatable_widget(Some(&res_dd));

    let rate_row = adw::ActionRow::builder()
        .title("Refresh rate")
        .subtitle(if rate_fixed && !matches!(setting, Setting::Exact { .. }) {
            "Picked with the resolution. Choose a resolution to set a rate."
        } else {
            "How many times a second the picture updates"
        })
        .build();
    let refs: Vec<&str> = rate_labels.iter().map(String::as_str).collect();
    let rate_dd = gtk::DropDown::from_strings(&refs);
    rate_dd.set_valign(gtk::Align::Center);
    rate_dd.set_selected(rate_selected as u32);
    rate_dd.set_sensitive(!rate_fixed);
    rate_dd.update_property(&[gtk::accessible::Property::Label(&format!(
        "Refresh rate of {name}"
    ))]);
    rate_row.add_suffix(&rate_dd);
    rate_row.set_activatable_widget(Some(&rate_dd));

    let current_rate = match &rate_values[rate_selected] {
        Rate::Mhz(r) => Some(*r),
        Rate::Auto => None,
    };
    {
        let (ctx, key, list, marks) = (ctx.clone(), key.clone(), list.to_vec(), marks.clone());
        res_dd.connect_selected_notify(move |d| {
            let new = match res_values.get(d.selected() as usize) {
                Some(Some(Setting::Keyword(k))) => k.clone(),
                Some(Some(Setting::Exact { res, .. })) => {
                    // Keep the rate if the new resolution has it, otherwise
                    // take the fastest one.
                    let rates = modes::rates(&list, *res);
                    let rate = current_rate
                        .filter(|r| rates.contains(r))
                        .or_else(|| rates.first().copied());
                    modes::value(&list, *res, rate)
                }
                _ => return,
            };
            let k = key.clone();
            ctx.apply_and_refresh(move |s| s.set(&k, new).map(|_| ()));
            marks.update(&ctx, &key);
        });
    }
    if let Setting::Exact { res, .. } = setting {
        let (ctx, key, list) = (ctx.clone(), key.clone(), list.to_vec());
        rate_dd.connect_selected_notify(move |d| {
            let rate = match rate_values.get(d.selected() as usize) {
                Some(Rate::Mhz(r)) => Some(*r),
                Some(Rate::Auto) => None,
                None => return,
            };
            let new = modes::value(&list, res, rate);
            let k = key.clone();
            ctx.apply_and_refresh(move |s| s.set(&k, new).map(|_| ()));
            marks.update(&ctx, &key);
        });
    }
    vec![res_row.upcast(), rate_row.upcast()]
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
        // A keyword such as `highest_resolution` stands for one of the
        // advertised modes.
        let mode = get(&m.name, "mode")
            .and_then(|v| v.as_str().map(str::to_owned))
            .map(|v| match modes::resolve_keyword(&m.modes, v.trim()) {
                Some(r) => format!("{}x{}", r.width, r.height),
                None => v,
            });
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
    let mut tiles: Vec<gtk::Box> = Vec::new();
    for p in start.iter() {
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

        tiles.push(tile);
    }
    let tiles = Rc::new(tiles);

    // One drag gesture on the area, not on each tile. A gesture on the tile
    // reports offsets relative to the tile, and the tile moves under the
    // pointer while dragging, so every update fed back into the next one and
    // the tile jumped back and forth (flickered). The area never moves, so
    // its offsets stay steady.
    let drag = gtk::GestureDrag::new();
    let active: Rc<Cell<Option<(usize, f64, f64)>>> = Rc::new(Cell::new(None));
    {
        let (state, active, tiles) = (state.clone(), active.clone(), tiles.clone());
        drag.connect_drag_begin(move |g, sx, sy| {
            let all = state.borrow();
            // Topmost tile under the pointer (later tiles draw on top).
            let hit = all.iter().enumerate().rev().find(|(_, p)| {
                let (x, y) = (ox + p.x * scale, oy + p.y * scale);
                sx >= x && sx < x + p.w * scale && sy >= y && sy < y + p.h * scale
            });
            match hit {
                Some((i, p)) => {
                    active.set(Some((i, p.x, p.y)));
                    tiles[i].add_css_class("um-dragging");
                    g.set_state(gtk::EventSequenceState::Claimed);
                }
                None => {
                    active.set(None);
                    g.set_state(gtk::EventSequenceState::Denied);
                }
            }
        });
    }
    {
        let (state, active, fixed, tiles) = (state.clone(), active.clone(), fixed.clone(), tiles.clone());
        drag.connect_drag_update(move |_, dx, dy| {
            let Some((i, x0, y0)) = active.get() else { return };
            let mut all = state.borrow_mut();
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
            if (p.x, p.y) != (all[i].x, all[i].y) {
                fixed.move_(&tiles[i], ox + p.x * scale, oy + p.y * scale);
            }
            all[i] = p;
        });
    }
    {
        let (state, active, tiles, ctx) = (state.clone(), active.clone(), tiles.clone(), ctx.clone());
        drag.connect_drag_end(move |_, _, _| {
            let Some((i, x0, y0)) = active.take() else { return };
            tiles[i].remove_css_class("um-dragging");
            let p = state.borrow()[i].clone();
            if (p.x.round(), p.y.round()) == (x0.round(), y0.round()) {
                return;
            }
            let key = KeyPath::from_segments(["output", p.name.as_str(), "position"]);
            let mut a = Array::new();
            a.push(p.x.round() as i64);
            a.push(p.y.round() as i64);
            ctx.apply_and_refresh(move |s| s.set(&key, Value::Array(a)).map(|_| ()));
        });
    }
    fixed.add_controller(drag);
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
    fn only_the_display_mode_gets_the_mode_menus() {
        assert!(is_mode_option("output.<name>.mode"));
        assert!(!is_mode_option("output.<name>.hdr.mode"));
        assert!(!is_mode_option("output.<name>.layout.mode"));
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
