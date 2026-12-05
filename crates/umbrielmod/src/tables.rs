//! Lists of tables such as `[[window_rule]]`, without GTK.
//!
//! Umbriel adds up these lists across files instead of letting one file
//! replace another's, so each entry is edited in the file it lives in, and
//! new entries go in the main file.

use umbriel_config::toml_edit::{ArrayOfTables, DocumentMut, Item, Table};
use umbriel_config::{ConfigSet, Error};

#[derive(Debug, Clone)]
pub struct Entry {
    pub file: usize,
    /// Position within that file's list.
    pub index: usize,
    pub table: Table,
}

fn list(set: &ConfigSet, file: usize, kind: &str) -> Option<ArrayOfTables> {
    set.file(file)
        .doc
        .get(kind)
        .and_then(Item::as_array_of_tables)
        .cloned()
}

fn list_mut<'a>(set: &'a mut ConfigSet, file: usize, kind: &str) -> Result<&'a mut ArrayOfTables, Error> {
    let doc = &mut set.file_mut(file)?.doc;
    if doc.get(kind).is_none() {
        doc.insert(kind, Item::ArrayOfTables(ArrayOfTables::new()));
    }
    doc.get_mut(kind)
        .and_then(Item::as_array_of_tables_mut)
        .ok_or_else(|| Error::NotATable { key: kind.to_owned() })
}

/// Every entry, in the order Umbriel applies them.
pub fn entries(set: &ConfigSet, kind: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    for &file in set.precedence() {
        if let Some(arr) = list(set, file, kind) {
            for (index, t) in arr.iter().enumerate() {
                out.push(Entry {
                    file,
                    index,
                    table: t.clone(),
                });
            }
        }
    }
    out
}

pub fn add(set: &mut ConfigSet, kind: &str, table: Table) -> Result<(), Error> {
    list_mut(set, 0, kind)?.push(table);
    Ok(())
}

pub fn replace(
    set: &mut ConfigSet,
    kind: &str,
    file: usize,
    index: usize,
    table: Table,
) -> Result<(), Error> {
    let arr = list_mut(set, file, kind)?;
    match arr.get_mut(index) {
        Some(slot) => {
            // Keep the comments written above the entry.
            let decor = slot.decor().clone();
            let position = slot.position();
            *slot = table;
            *slot.decor_mut() = decor;
            slot.set_position(position);
            Ok(())
        }
        None => Err(Error::NotATable {
            key: format!("{kind}[{index}]"),
        }),
    }
}

pub fn remove(set: &mut ConfigSet, kind: &str, file: usize, index: usize) -> Result<(), Error> {
    let arr = list_mut(set, file, kind)?;
    if index < arr.len() {
        arr.remove(index);
    }
    if arr.is_empty() {
        set.file_mut(file)?.doc.remove(kind);
    }
    Ok(())
}

/// Swap an entry with the next one in the same file.
pub fn move_down(set: &mut ConfigSet, kind: &str, file: usize, index: usize) -> Result<(), Error> {
    let arr = list_mut(set, file, kind)?;
    if index + 1 >= arr.len() {
        return Ok(());
    }
    let mut tables: Vec<Table> = arr.iter().cloned().collect();
    tables.swap(index, index + 1);
    // Positions decide print order and comments belong to the place in
    // the file, so swap those back.
    let (a, b) = (tables[index].position(), tables[index + 1].position());
    tables[index].set_position(b);
    tables[index + 1].set_position(a);
    let (da, db) = (tables[index].decor().clone(), tables[index + 1].decor().clone());
    *tables[index].decor_mut() = db;
    *tables[index + 1].decor_mut() = da;
    arr.clear();
    for t in tables {
        arr.push(t);
    }
    Ok(())
}

/// A value inside an entry, by dotted path such as `match.app_id`.
pub fn get_path<'a>(table: &'a Table, path: &[&str]) -> Option<&'a Item> {
    let (last, parents) = path.split_last()?;
    let mut t: &dyn umbriel_config::toml_edit::TableLike = table;
    for p in parents {
        t = t.get(p)?.as_table_like()?;
    }
    t.get(last)
}

/// Set or remove a value inside an entry. Missing parent tables are made
/// as dotted keys (`match.app_id = …`), and emptied ones are removed.
pub fn set_path(table: &mut Table, path: &[&str], value: Option<umbriel_config::toml_edit::Value>) {
    let Some((first, rest)) = path.split_first() else {
        return;
    };
    if rest.is_empty() {
        match value {
            Some(v) => {
                // Keep the key's place and comments when it already exists.
                match table.get_mut(first).and_then(Item::as_value_mut) {
                    Some(old) => {
                        let decor = old.decor().clone();
                        *old = v;
                        *old.decor_mut() = decor;
                    }
                    None => {
                        table.insert(first, Item::Value(v));
                    }
                }
            }
            None => {
                table.remove(first);
            }
        }
        return;
    }
    if value.is_none() && !table.contains_key(first) {
        return;
    }
    let entry = table.entry(first).or_insert_with(|| {
        let mut t = Table::new();
        t.set_dotted(true);
        Item::Table(t)
    });
    if let Some(inline) = entry.as_inline_table().cloned() {
        *entry = Item::Table(inline.into_table());
    }
    if let Some(sub) = entry.as_table_mut() {
        set_path(sub, rest, value);
        if sub.is_empty() {
            table.remove(first);
        }
    }
}

/// One entry as TOML, for the text editor.
pub fn render(kind: &str, table: &Table) -> String {
    let mut doc = DocumentMut::new();
    let mut arr = ArrayOfTables::new();
    let mut t = table.clone();
    t.decor_mut().clear();
    t.set_position(None);
    arr.push(t);
    doc.insert(kind, Item::ArrayOfTables(arr));
    doc.to_string()
}

/// Read an entry back from the editor. Accepts the `[[kind]]` header or
/// bare keys.
pub fn parse(kind: &str, text: &str) -> Result<Table, String> {
    let doc: DocumentMut = text
        .parse()
        .map_err(|e: umbriel_config::toml_edit::TomlError| e.to_string())?;
    if let Some(arr) = doc.get(kind).and_then(Item::as_array_of_tables) {
        if arr.len() != 1 || doc.len() != 1 {
            return Err(format!("Write exactly one [[{kind}]] entry"));
        }
        let mut t = arr.get(0).cloned().unwrap_or_default();
        t.set_position(None);
        tidy(&mut t);
        return Ok(t);
    }
    let mut t = doc.as_table().clone();
    tidy(&mut t);
    Ok(t)
}

/// Drop blank lines typed between keys, keeping comments.
fn tidy(t: &mut Table) {
    for (mut key, _) in t.iter_mut() {
        let blank = key
            .leaf_decor()
            .prefix()
            .and_then(|p| p.as_str())
            .is_some_and(|p| p.trim().is_empty());
        if blank {
            key.leaf_decor_mut().set_prefix("");
        }
    }
}

/// A one-line title and subtitle for the list.
pub fn summary(table: &Table) -> (String, String) {
    let flat = |item: &Item| -> String {
        match item {
            Item::Value(v) => v.to_string().trim().to_owned(),
            Item::Table(t) => t
                .iter()
                .map(|(k, v)| format!("{k} = {}", v.to_string().trim()))
                .collect::<Vec<_>>()
                .join(", "),
            _ => "…".to_owned(),
        }
    };
    let title = if let Some(name) = table.get("name").and_then(Item::as_str) {
        name.to_owned()
    } else if let Some(m) = table.get("match") {
        match m.as_table_like() {
            Some(t) => t
                .iter()
                .map(|(k, v)| format!("{k} = {}", v.to_string().trim()))
                .collect::<Vec<_>>()
                .join(", "),
            None => flat(m),
        }
    } else {
        "Every window".to_owned()
    };
    let rest = table
        .iter()
        .filter(|(k, _)| *k != "match" && *k != "name")
        .map(|(k, v)| format!("{k} = {}", flat(v)))
        .collect::<Vec<_>>()
        .join(", ");
    (
        if title.is_empty() {
            "Rule".to_owned()
        } else {
            title
        },
        rest,
    )
}

#[cfg(test)]
mod path_tests {
    use super::*;

    #[test]
    fn set_and_clear_dotted_values() {
        let mut t = parse("window_rule", "floating = true\n").unwrap();
        set_path(&mut t, &["match", "app_id"], Some("firefox".into()));
        assert_eq!(
            get_path(&t, &["match", "app_id"]).and_then(Item::as_str),
            Some("firefox")
        );
        assert!(render("window_rule", &t).contains("match.app_id = \"firefox\""));
        set_path(&mut t, &["match", "app_id"], None);
        assert!(t.get("match").is_none());
        set_path(&mut t, &["floating"], None);
        assert!(t.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn load(text: &str) -> (tempfile::TempDir, ConfigSet) {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.toml");
        fs::write(&p, text).unwrap();
        let set = ConfigSet::load(&p).unwrap();
        (dir, set)
    }

    const TWO: &str = "# Rules\n[[window_rule]]\nmatch.app_id = \"firefox\"\nopacity = 0.9\n\n[[window_rule]]\nmatch.app_id = \"kitty\"\nfloating = true\n";

    #[test]
    fn lists_and_summarizes() {
        let (_d, set) = load(TWO);
        let e = entries(&set, "window_rule");
        assert_eq!(e.len(), 2);
        assert_eq!(
            summary(&e[0].table),
            ("app_id = \"firefox\"".into(), "opacity = 0.9".into())
        );
    }

    #[test]
    fn edits_in_place_and_reorders() {
        let (_d, mut set) = load(TWO);
        let t = parse(
            "window_rule",
            "[[window_rule]]\nmatch.app_id = \"firefox\"\n\nopacity = 0.8\n",
        )
        .unwrap();
        replace(&mut set, "window_rule", 0, 0, t).unwrap();
        move_down(&mut set, "window_rule", 0, 0).unwrap();
        let text = set.main().doc.to_string();
        let kitty = text.find("kitty").unwrap();
        let firefox = text.find("firefox").unwrap();
        assert!(kitty < firefox, "{text}");
        assert!(
            text.contains("match.app_id = \"firefox\"\nopacity = 0.8\n"),
            "{text}"
        );
        assert!(text.starts_with("# Rules\n"), "{text}");
    }

    #[test]
    fn add_remove_and_round_trip() {
        let (_d, mut set) = load("[general]\nxwayland = true\n");
        let t = parse("scratchpad", "name = \"term\"").unwrap();
        add(&mut set, "scratchpad", t).unwrap();
        let e = entries(&set, "scratchpad");
        assert_eq!(
            render("scratchpad", &e[0].table),
            "[[scratchpad]]\nname = \"term\"\n"
        );
        remove(&mut set, "scratchpad", 0, 0).unwrap();
        assert_eq!(set.main().doc.to_string(), "[general]\nxwayland = true\n");
        assert!(parse("scratchpad", "[[scratchpad]]\nname='a'\n[[scratchpad]]\nname='b'").is_err());
    }
}
