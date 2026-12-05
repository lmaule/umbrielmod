//! `umbriel config schema --json`: every key the installed Umbriel accepts.

use serde::Deserialize;

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Schema {
    pub version: String,
    pub revision: Option<String>,
    pub options: Vec<SchemaOption>,
}

/// One key. `path` uses `name[]` for entries of an array of tables
/// (`window_rule[].match.app_id`) and `<name>` for a user-chosen key
/// (`output.<name>.scale`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SchemaOption {
    pub path: String,
    /// `bool`, `int`, `float`, `string`, `string_array`, `color`,
    /// `int_array`, `int_or_string`, `int_or_string_array`, or a grouping
    /// type: `table`, `map`, `array_of_tables`.
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub values: Vec<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub format: Option<String>,
    pub default: Option<serde_json::Value>,
}

impl SchemaOption {
    /// The top-level section, such as `appearance` for
    /// `appearance.blur.enabled`.
    pub fn section(&self) -> &str {
        let end = self.path.find(['.', '[']).unwrap_or(self.path.len());
        &self.path[..end]
    }

    pub fn is_group(&self) -> bool {
        matches!(self.kind.as_str(), "table" | "map" | "array_of_tables")
    }
}

impl Schema {
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes).map_err(|e| Error::Umbriel(format!("bad schema JSON: {e}")))
    }

    pub fn find(&self, path: &str) -> Option<&SchemaOption> {
        self.options.iter().find(|o| o.path == path)
    }

    /// Options whose path starts with `section`, leaf keys only.
    pub fn section<'a>(&'a self, section: &'a str) -> impl Iterator<Item = &'a SchemaOption> + 'a {
        self.options
            .iter()
            .filter(move |o| !o.is_group() && o.section() == section)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_schema_json() {
        let json = br#"{"version":"0.1.0","revision":null,"options":[
            {"path":"appearance","type":"table"},
            {"path":"appearance.border_width","type":"int","min":0,"max":64,"default":2},
            {"path":"layout.mode","type":"string","values":["scrolling","dwindle","master","stacking"],"default":"scrolling"},
            {"path":"window_rule[].match.app_id","type":"string"}]}"#;
        let s = Schema::from_json(json).unwrap();
        assert_eq!(s.version, "0.1.0");
        assert_eq!(s.section("appearance").count(), 1);
        assert_eq!(s.find("layout.mode").unwrap().values.len(), 4);
        assert_eq!(s.options[3].section(), "window_rule");
    }
}
