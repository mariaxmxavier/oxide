//! Port for file, directory and link operations.

use std::path::{Path, PathBuf};

use thiserror::Error;

/// A file system operation failed.
#[derive(Debug, Error)]
pub enum FsError {
    /// Generic I/O failure.
    #[error("{path}: {reason}")]
    Io {
        /// Path involved.
        path: PathBuf,
        /// Operating system message.
        reason: String,
    },
    /// Symbolic link creation needs Developer Mode or administrator rights.
    #[error("symbolic links need Developer Mode or administrator rights: {path}")]
    LinkPrivilege {
        /// Link path that could not be created.
        path: PathBuf,
    },
}

/// File system access. Missing paths on removal are `Ok`.
pub trait FileSystem {
    /// True when the path exists (file or directory, following links).
    fn exists(&self, path: &Path) -> bool;
    /// True when the path is a directory.
    fn is_dir(&self, path: &Path) -> bool;
    /// Creates a directory and its parents.
    ///
    /// # Errors
    /// Returns [`FsError::Io`] on failure.
    fn create_dir_all(&self, path: &Path) -> Result<(), FsError>;
    /// Creates an empty file if absent; never truncates.
    ///
    /// # Errors
    /// Returns [`FsError::Io`] on failure.
    fn create_empty_file(&self, path: &Path) -> Result<(), FsError>;
    /// Renames within one volume.
    ///
    /// # Errors
    /// Returns [`FsError::Io`] on failure.
    fn rename(&self, from: &Path, to: &Path) -> Result<(), FsError>;
    /// Copies a file and returns the byte count.
    ///
    /// # Errors
    /// Returns [`FsError::Io`] on failure.
    fn copy(&self, from: &Path, to: &Path) -> Result<u64, FsError>;
    /// Removes a file; a missing file is `Ok`.
    ///
    /// # Errors
    /// Returns [`FsError::Io`] on failure.
    fn remove_file(&self, path: &Path) -> Result<(), FsError>;
    /// Removes a directory tree; a missing path is `Ok`.
    ///
    /// # Errors
    /// Returns [`FsError::Io`] on failure.
    fn remove_dir_all(&self, path: &Path) -> Result<(), FsError>;
    /// Creates a file symbolic link.
    ///
    /// # Errors
    /// Returns [`FsError::LinkPrivilege`] when the privilege is missing, else [`FsError::Io`].
    fn symlink_file(&self, target: &Path, link: &Path) -> Result<(), FsError>;
    /// Creates a hard link on the same volume.
    ///
    /// # Errors
    /// Returns [`FsError::Io`] on failure.
    fn hard_link(&self, target: &Path, link: &Path) -> Result<(), FsError>;
    /// Returns the target of a symbolic link, or `None` when not a link.
    fn read_link(&self, path: &Path) -> Option<PathBuf>;
    /// Returns the file length, or `None` when missing.
    fn file_len(&self, path: &Path) -> Option<u64>;
    /// Lists immediate subdirectories; empty when the parent is missing.
    ///
    /// # Errors
    /// Returns [`FsError::Io`] when the directory exists but cannot be read.
    fn list_dirs(&self, path: &Path) -> Result<Vec<PathBuf>, FsError>;
}
