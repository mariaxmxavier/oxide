//! Port for backup and overlay records (JSON files under the install layout).

use std::path::Path;

use thiserror::Error;

use crate::domain::env::PriorValue;
use crate::domain::pins::{OverlayRecord, Pins};

/// A state record could not be read or written.
#[derive(Debug, Error)]
#[error("state: {0}")]
pub struct StateError(pub String);

/// Persists backups and overlay markers.
pub trait StateStore {
    /// Writes the dependency pins used by the installation.
    fn write_pins(&self, path: &Path, pins: &Pins) -> Result<(), StateError>;
    /// Reads dependency pins saved by an earlier installation. Missing or malformed records
    /// are errors so callers can deliberately fall back to repository manifests.
    fn read_pins(&self, path: &Path) -> Result<Pins, StateError>;
    /// Writes `dir/env.json` with the prior user environment values.
    ///
    /// # Errors
    /// Returns [`StateError`] on write failure.
    fn write_backup(&self, dir: &Path, prior: &[PriorValue]) -> Result<(), StateError>;
    /// Reads `dir/env.json`.
    ///
    /// # Errors
    /// Returns [`StateError`] when the file is missing or malformed.
    fn read_backup(&self, dir: &Path) -> Result<Vec<PriorValue>, StateError>;
    /// Writes `sill_dir/oxide-overlay.json`.
    ///
    /// # Errors
    /// Returns [`StateError`] on write failure.
    fn write_overlay(&self, sill_dir: &Path, record: &OverlayRecord) -> Result<(), StateError>;
    /// Reads `sill_dir/oxide-overlay.json`, or `None` when missing or malformed.
    fn read_overlay(&self, sill_dir: &Path) -> Option<OverlayRecord>;
}
