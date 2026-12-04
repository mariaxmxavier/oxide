//! Port for locating the repository and reading the dependency manifests.

use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::domain::pins::Pins;

/// A manifest or the repository root could not be read.
#[derive(Debug, Error)]
#[error("manifest: {0}")]
pub struct ManifestError(pub String);

/// Reads pins from the repository.
pub trait ManifestSource {
    /// Finds the repository root: the nearest ancestor of the working directory whose
    /// `Cargo.toml` declares `[workspace]`.
    ///
    /// # Errors
    /// Returns [`ManifestError`] when no root is found.
    fn repo_root(&self) -> Result<PathBuf, ManifestError>;
    /// Reads `dependencies/sill/dependency.toml` and `dependencies/codex/dependency.toml`.
    ///
    /// # Errors
    /// Returns [`ManifestError`] on a missing file, unsupported line or missing key.
    fn load_pins(&self, repo_root: &Path) -> Result<Pins, ManifestError>;
}
