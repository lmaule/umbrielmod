//! Startup and environment: `general.autostart` and `[environment]`.

use adw::prelude::*;
use umbriel_config::toml_edit::{Array, Item, Value};
use umbriel_config::KeyPath;

use crate::pages::icon_button;
use crate::rows::Ctx;

const RESERVED: &[&str] = &[
    "WAYLAND_DISPLAY",
    "WAYLAND_SOCKET",
    "DISPLAY",
    "UMBRIEL_SOCKET",
    "LIBEI_SOCKET",
    "XDG_CURRENT_DESKTOP",
    "XDG_SESSION_DESKTOP",
    "XDG_SESSION_TYPE",
    "UMBRIEL_DINIT_READY_FD",
];

pub fn build(ctx: &Ctx, page: &adw::PreferencesPage) {
    autostart(ctx, page);
    environment(ctx, page);
}

fn autostart(ctx: &Ctx, page: &adw::PreferencesPage) {
    let key = KeyPath::from_segments(["general", "autostart"]);
    let commands: Vec<String> = ctx
        .state
        .borrow()
        .set
        .get(&key)
        .and_then(|(i, _)| i.as_array().cloned())
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
        .unwrap_or_default();
    let g = adw::PreferencesGroup::builder()
        .title("Autostart")
        .description("Commands started with your session. Changes apply the next time you log in.")
        .build();
    for (i, cmd) in commands.iter().enumerate() {
        let row = adw::EntryRow::builder()
            .title("Command")
            .text(cmd)
            .show_apply_button(true)
            .build();
        let (c, list) = (ctx.clone(), commands.clone());
        row.connect_apply(move |r| {
            let mut l = list.clone();
            l[i] = r.text().to_string();
            write_autostart(&c, l);
        });
        let delete = icon_button("user-trash-symbolic", "Remove");
        let (c, list) = (ctx.clone(), commands.clone());
        delete.connect_clicked(move |_| {
            let mut l = list.clone();
            l.remove(i);
            write_autostart(&c, l);
        });
        row.add_suffix(&delete);
        g.add(&row);
    }
    let add = adw::EntryRow::builder()
        .title("Add a command")
        .show_apply_button(true)
        .build();
    let (c, list) = (ctx.clone(), commands);
    add.connect_apply(move |r| {
        let t = r.text().trim().to_owned();
        if !t.is_empty() {
            let mut l = list.clone();
            l.push(t);
            write_autostart(&c, l);
        }
    });
    g.add(&add);
    page.add(&g);
}

fn write_autostart(ctx: &Ctx, list: Vec<String>) {
    let key = KeyPath::from_segments(["general", "autostart"]);
    ctx.apply_and_refresh(move |s| {
        let arr: Array = list.iter().map(String::as_str).collect();
        s.set(&key, Value::Array(arr)).map(|_| ())
    });
}

fn environment(ctx: &Ctx, page: &adw::PreferencesPage) {
    // Names from every file; the value shown is the one in effect.
    let vars: Vec<(String, String, bool)> = {
        let st = ctx.state.borrow();
        let env = KeyPath::from_segments(["environment"]);
        let mut names: Vec<String> = Vec::new();
        for idx in st.set.definers(&env) {
            if let Some(t) = st.set.file(idx).get(&env).and_then(Item::as_table_like) {
                for (k, _) in t.iter() {
                    if !names.iter().any(|n| n == k) {
                        names.push(k.to_owned());
                    }
                }
            }
        }
        names
            .into_iter()
            .map(|n| {
                let k = KeyPath::from_segments(["environment", n.as_str()]);
                let (val, managed) = st
                    .set
                    .get(&k)
                    .map(|(i, f)| (i.as_str().unwrap_or("").to_owned(), st.set.file(f).is_managed()))
                    .unwrap_or_default();
                (n, val, managed)
            })
            .collect()
    };
    let g = adw::PreferencesGroup::builder()
        .title("Environment variables")
        .description("Set for everything started in your session. Changes apply the next time you log in.")
        .build();
    for (name, value, managed) in vars {
        let row = adw::EntryRow::builder()
            .title(&name)
            .text(&value)
            .show_apply_button(true)
            .editable(!managed)
            .build();
        let key = KeyPath::from_segments(["environment", name.as_str()]);
        let c = ctx.clone();
        let k = key.clone();
        row.connect_apply(move |r| c.set(&k, r.text().as_str()));
        if !managed {
            let delete = icon_button("user-trash-symbolic", "Remove");
            let c = ctx.clone();
            delete.connect_clicked(move |_| c.apply_and_refresh(|s| s.unset(&key).map(|_| ())));
            row.add_suffix(&delete);
        }
        g.add(&row);
    }
    let add = adw::EntryRow::builder()
        .title("Add NAME=value")
        .show_apply_button(true)
        .build();
    let c = ctx.clone();
    add.connect_apply(move |r| {
        let text = r.text();
        let Some((name, value)) = text.split_once('=') else {
            (c.toast)("Write it as NAME=value");
            return;
        };
        let name = name.trim();
        let valid = name
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
            && name.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        if !valid {
            (c.toast)("Names use letters, digits and _, and can't start with a digit");
            return;
        }
        if RESERVED.contains(&name) {
            (c.toast)(&format!("Umbriel sets {name} itself"));
            return;
        }
        let key = KeyPath::from_segments(["environment", name]);
        let value = value.trim().to_owned();
        c.apply_and_refresh(move |s| s.set(&key, value.as_str()).map(|_| ()));
    });
    g.add(&add);
    page.add(&g);
}
