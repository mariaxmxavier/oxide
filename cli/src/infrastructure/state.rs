//! `JsonStateStore`: backup and overlay records as JSON files.
//!
//! Records are written with `serde_json` and read back through `serde_json::Value`, so
//! malformed files surface as [`StateError`] or `None`, never as a panic.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use crate::application::ports::state::{StateError, StateStore};
use crate::domain::env::PriorValue;
use crate::domain::pins::OverlayRecord;

/// Backup file name inside a backup directory.
const BACKUP_FILE: &str = "env.json";
/// Overlay marker file name inside the Sill version directory.
const OVERLAY_FILE: &str = "oxide-overlay.json";

/// Stores backups and overlay markers as pretty-printed JSON.
#[derive(Debug, Default, Clone, Copy)]
pub struct JsonStateStore;

impl StateStore for JsonStateStore {
    fn write_backup(&self, dir: &Path, prior: &[PriorValue]) -> Result<(), StateError> {
        let variables: Vec<Value> = prior
            .iter()
            .map(|entry| json!({ "name": entry.name, "value": entry.value }))
            .collect();
        write_json(&dir.join(BACKUP_FILE), &json!({ "variables": variables }))
    }

    fn read_backup(&self, dir: &Path) -> Result<Vec<PriorValue>, StateError> {
        let path = dir.join(BACKUP_FILE);
        let doc = read_value(&path)?;
        let variables = doc
            .get("variables")
            .and_then(Value::as_array)
            .ok_or_else(|| malformed(&path))?;
        variables
            .iter()
            .map(|entry| {
                let name = entry
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| malformed(&path))?;
                let value = match entry.get("value") {
                    Some(Value::Null) => None,
                    Some(Value::String(text)) => Some(text.clone()),
                    _ => return Err(malformed(&path)),
                };
                Ok(PriorValue {
                    name: name.to_string(),
                    value,
                })
            })
            .collect()
    }

    fn write_overlay(&self, sill_dir: &Path, record: &OverlayRecord) -> Result<(), StateError> {
        write_json(
            &sill_dir.join(OVERLAY_FILE),
            &json!({
                "fork_bash_sha256": record.fork_bash,
                "installed_bash_sha256": record.installed_bash,
                "installed_sh_sha256": record.installed_sh,
            }),
        )
    }

    fn read_overlay(&self, sill_dir: &Path) -> Option<OverlayRecord> {
        let doc = read_value(&sill_dir.join(OVERLAY_FILE)).ok()?;
        let field = |key: &str| doc.get(key).and_then(Value::as_str).map(str::to_string);
        Some(OverlayRecord {
            fork_bash: field("fork_bash_sha256")?,
            installed_bash: field("installed_bash_sha256")?,
            installed_sh: field("installed_sh_sha256")?,
        })
    }
}

/// Writes `value` as pretty JSON with a trailing newline, creating parent directories.
fn write_json(path: &Path, value: &Value) -> Result<(), StateError> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|err| StateError(format!("{}: {err}", path.display())))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| StateError(format!("{}: {err}", parent.display())))?;
    }
    fs::write(path, format!("{text}\n"))
        .map_err(|err| StateError(format!("{}: {err}", path.display())))
}

/// Reads and parses a JSON file.
fn read_value(path: &Path) -> Result<Value, StateError> {
    let text =
        fs::read_to_string(path).map_err(|err| StateError(format!("{}: {err}", path.display())))?;
    serde_json::from_str(&text).map_err(|_| malformed(path))
}

/// Error for a file that exists but does not have the expected shape.
fn malformed(path: &Path) -> StateError {
    StateError(format!("{}: malformed state record", path.display()))
}
