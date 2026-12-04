//! The config engine behind UmbrielMod.
//!
//! - [`ConfigSet`] loads `config.toml` and every file it includes, keeping
//!   comments and formatting, and knows which file a setting's value comes
//!   from (Umbriel merges includes first and the including file last).
//! - [`save`] validates the edited files with `umbriel config validate`
//!   before touching anything, backs up the originals with [`BackupStore`],
//!   then replaces each file atomically.
//! - [`UmbrielCli`] runs the `umbriel` binary for validation and the schema.

mod backup;
mod config_set;
mod error;
mod key;
pub mod paths;
mod save;
mod schema;
mod validate;

pub use backup::{Backup, BackupStore};
pub use config_set::{ConfigFile, ConfigSet, IncludeRef, Owner};
pub use error::Error;
pub use key::KeyPath;
pub use save::{save, SaveReport};
pub use schema::{Schema, SchemaOption};
pub use validate::{Diagnostic, Severity, SkipValidation, UmbrielCli, Validation, Validator};

pub use toml_edit;

pub type Result<T, E = Error> = std::result::Result<T, E>;
