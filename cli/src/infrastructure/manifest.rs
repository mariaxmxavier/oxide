//! Finds the Cargo workspace root used to build Oxide's native binaries.

use std::path::{Path, PathBuf};

use toml_edit::DocumentMut;

use crate::application::ports::manifest::{ManifestError, ManifestSource};
/// Locates the repository checkout on disk.
#[derive(Debug, Default, Clone, Copy)]
pub struct FileManifestSource;

impl ManifestSource for FileManifestSource {
    fn repo_root(&self) -> Result<PathBuf, ManifestError> {
        let start = std::env::current_dir()
            .map_err(|err| ManifestError(format!("current directory: {err}")))?;
        start
            .ancestors()
            .find(|dir| is_workspace_root(dir))
            .map(Path::to_path_buf)
            .ok_or_else(|| {
                ManifestError(
                    "no Cargo.toml with [workspace] above the current directory".to_string(),
                )
            })
    }
}

/// True when `dir/Cargo.toml` exists and declares a `[workspace]` table.
fn is_workspace_root(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("Cargo.toml"))
        .ok()
        .and_then(|text| text.parse::<DocumentMut>().ok())
        .is_some_and(|doc| doc.contains_key("workspace"))
}
