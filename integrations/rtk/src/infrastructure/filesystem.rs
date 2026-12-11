//! Filesystem adapter backed by `std::fs`.

use std::fs;
use std::path::Path;

use crate::application::ports::{FileSystem, PortError};

/// `FileSystem` backed by `std::fs`.
pub struct StdFileSystem;

impl FileSystem for StdFileSystem {
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn create_dir_all(&self, path: &Path) -> Result<(), PortError> {
        fs::create_dir_all(path)
            .map_err(|error| PortError(format!("cannot create {}: {error}", path.display())))
    }

    fn copy(&self, from: &Path, to: &Path) -> Result<(), PortError> {
        fs::copy(from, to).map(|_| ()).map_err(|error| {
            PortError(format!(
                "cannot copy {} to {}: {error}",
                from.display(),
                to.display()
            ))
        })
    }
}
