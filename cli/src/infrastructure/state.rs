//! `JsonStateStore`: backup and overlay records as JSON files.
//!
//! Records are written with `serde_json` and read back through `serde_json::Value`, so
//! malformed files surface as [`StateError`] or `None`, never as a panic.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use crate::application::ports::state::{StateError, StateStore};
use crate::domain::env::PriorValue;
use crate::domain::pins::{CodexPin, OverlayRecord, Pins, SillPin};

/// Backup file name inside a backup directory.
const BACKUP_FILE: &str = "env.json";
/// Overlay marker file name inside the Sill version directory.
const OVERLAY_FILE: &str = "oxide-overlay.json";

/// Stores backups and overlay markers as pretty-printed JSON.
#[derive(Debug, Default, Clone, Copy)]
pub struct JsonStateStore;

impl StateStore for JsonStateStore {
    fn write_pins(&self, path: &Path, pins: &Pins) -> Result<(), StateError> {
        write_json_atomic(
            path,
            &json!({
                "sill": {
                    "version": pins.sill.version,
                    "fork_url": pins.sill.fork_url,
                    "fork_branch": pins.sill.fork_branch,
                    "fork_commit": pins.sill.fork_commit,
                    "release_url": pins.sill.release_url,
                    "release_sha256": pins.sill.release_sha256,
                    "asset": pins.sill.asset,
                    "shell_dir": pins.sill.shell_dir,
                },
                "codex": {
                    "policy": pins.codex.policy,
                    "patch_base": pins.codex.patch_base,
                }
            }),
        )
    }

    fn read_pins(&self, path: &Path) -> Result<Pins, StateError> {
        let doc = read_value(path)?;
        let field = |table: &str, key: &str| {
            doc.get(table)
                .and_then(Value::as_object)
                .and_then(|object| object.get(key))
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| malformed(path))
        };
        Ok(Pins {
            sill: SillPin {
                version: field("sill", "version")?,
                fork_url: field("sill", "fork_url")?,
                fork_branch: field("sill", "fork_branch")?,
                fork_commit: field("sill", "fork_commit")?,
                release_url: field("sill", "release_url")?,
                release_sha256: field("sill", "release_sha256")?,
                asset: field("sill", "asset")?,
                shell_dir: field("sill", "shell_dir")?,
            },
            codex: CodexPin {
                policy: field("codex", "policy")?,
                patch_base: field("codex", "patch_base")?,
            },
        })
    }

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

/// Atomically replaces a state file via a sibling temporary file. A failed replacement leaves
/// the previous pin snapshot available to uninstall.
fn write_json_atomic(path: &Path, value: &Value) -> Result<(), StateError> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|err| StateError(format!("{}: {err}", path.display())))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| StateError(format!("{}: {err}", parent.display())))?;
    }
    let temp = path.with_extension(format!("tmp-{}", std::process::id()));
    fs::write(&temp, format!("{text}\n"))
        .map_err(|err| StateError(format!("{}: {err}", temp.display())))?;
    if let Err(err) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(StateError(format!("{}: {err}", path.display())));
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_pins() -> Pins {
        Pins {
            sill: SillPin {
                version: "0.6.4".to_owned(),
                fork_url: "https://example.test/sill".to_owned(),
                fork_branch: "oxide/main".to_owned(),
                fork_commit: "abc123".to_owned(),
                release_url: "https://example.test/sill.zip".to_owned(),
                release_sha256: "a".repeat(64),
                asset: "sill.zip".to_owned(),
                shell_dir: "sill".to_owned(),
            },
            codex: CodexPin {
                policy: "latest".to_owned(),
                patch_base: "rust-v0.174.0".to_owned(),
            },
        }
    }

    #[test]
    fn pins_round_trip_through_install_state_file() -> Result<(), Box<dyn std::error::Error>> {
        let path = std::env::temp_dir().join(format!("oxide-pins-{}.json", std::process::id()));
        let store = JsonStateStore;
        let pins = sample_pins();

        store.write_pins(&path, &pins)?;
        assert_eq!(store.read_pins(&path)?, pins);

        fs::remove_file(path)?;
        Ok(())
    }

    #[test]
    fn malformed_pins_file_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
        let path = std::env::temp_dir().join(format!("oxide-pins-bad-{}.json", std::process::id()));
        fs::write(&path, "{\"sill\":{}} ")?;

        assert!(JsonStateStore.read_pins(&path).is_err());

        fs::remove_file(path)?;
        Ok(())
    }
}
