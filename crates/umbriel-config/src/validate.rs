//! Running `umbriel config validate` and `umbriel config schema`.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

use crate::schema::Schema;
use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

/// One problem reported by `umbriel config validate --json`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Diagnostic {
    pub severity: Severity,
    pub message: String,
    pub file: Option<PathBuf>,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

impl Diagnostic {
    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Validation {
    pub valid: bool,
    #[serde(default)]
    pub path: Option<PathBuf>,
    #[serde(default)]
    pub diagnostics: Vec<Diagnostic>,
}

impl Validation {
    pub fn has_errors(&self) -> bool {
        !self.valid || self.diagnostics.iter().any(Diagnostic::is_error)
    }
}

/// Checks a config file before it is saved.
pub trait Validator {
    fn validate(&self, main: &Path) -> Result<Validation>;
}

/// Accepts everything. For when Umbriel isn't installed, and for tests.
pub struct SkipValidation;

impl Validator for SkipValidation {
    fn validate(&self, main: &Path) -> Result<Validation> {
        Ok(Validation {
            valid: true,
            path: Some(main.to_path_buf()),
            diagnostics: Vec::new(),
        })
    }
}

/// The `umbriel` command line tool. Neither command needs a running
/// compositor.
#[derive(Debug, Clone)]
pub struct UmbrielCli {
    /// The program to run, `umbriel` by default.
    pub program: PathBuf,
    /// Arguments placed before Umbriel's own, for wrappers such as
    /// `flatpak-spawn --host umbriel`.
    pub prefix_args: Vec<String>,
}

impl Default for UmbrielCli {
    fn default() -> Self {
        Self {
            program: "umbriel".into(),
            prefix_args: Vec::new(),
        }
    }
}

impl UmbrielCli {
    fn run(&self, args: &[&str]) -> Result<std::process::Output> {
        Command::new(&self.program)
            .args(&self.prefix_args)
            .args(args)
            .output()
            .map_err(|e| Error::Umbriel(format!("{}: {e}", self.program.display())))
    }

    /// `umbriel config schema --json`.
    pub fn schema(&self) -> Result<Schema> {
        let out = self.run(&["config", "schema", "--json"])?;
        if !out.status.success() {
            return Err(Error::Umbriel(String::from_utf8_lossy(&out.stderr).into_owned()));
        }
        Schema::from_json(&out.stdout)
    }
}

impl UmbrielCli {
    /// `umbriel outputs --json`: connected monitors. Needs a running
    /// compositor.
    pub fn outputs(&self) -> Result<serde_json::Value> {
        let out = self.run(&["outputs", "--json"])?;
        if !out.status.success() {
            return Err(Error::Umbriel(String::from_utf8_lossy(&out.stderr).into_owned()));
        }
        serde_json::from_slice(&out.stdout).map_err(|e| Error::Umbriel(format!("bad outputs JSON: {e}")))
    }
}

impl Validator for UmbrielCli {
    /// `umbriel config validate -c <main> --json`. The command exits
    /// nonzero when it finds problems, so the JSON is read either way.
    fn validate(&self, main: &Path) -> Result<Validation> {
        let main = main.to_string_lossy();
        let out = self.run(&["config", "validate", "-c", &main, "--json"])?;
        serde_json::from_slice(&out.stdout).map_err(|e| {
            Error::Umbriel(format!(
                "unexpected validate output ({e}): {}",
                String::from_utf8_lossy(&out.stderr)
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_validate_json() {
        let json = r#"{"valid":false,"path":"/c/config.toml","diagnostics":[
            {"severity":"error","message":"unknown key general.nope","file":"/c/config.toml","line":3,"column":1},
            {"severity":"warning","message":"something","file":null,"line":null,"column":null}]}"#;
        let v: Validation = serde_json::from_str(json).unwrap();
        assert!(v.has_errors());
        assert_eq!(v.diagnostics[0].line, Some(3));
        assert_eq!(v.diagnostics[1].severity, Severity::Warning);
        assert_eq!(v.diagnostics[1].file, None);
    }
}
