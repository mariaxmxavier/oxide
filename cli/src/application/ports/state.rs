//! Atomic state and file operations used during activation.

use std::io;
use std::path::Path;

/// Lifetime guard for the exclusive installation lock; released when dropped.
pub trait InstallLock {}

/// A private temporary directory removed when its guard is dropped.
pub trait Scratch {
    /// Directory usable by staged agent probes and manifests.
    fn path(&self) -> &Path;
}

/// Operating system primitives required by the transaction protocol.
pub trait StateStore {
    /// Refuses reparse points (junctions and symbolic links) in any existing component of
    /// `path` below `root`.
    ///
    /// # Errors
    /// Returns an error for a reparse point, an escape from `root` or an I/O failure.
    fn check_path(&self, root: &Path, path: &Path) -> io::Result<()>;

    /// Acquires the exclusive installation lock beneath `root`. The operating system
    /// releases it when the process ends, so a crashed run never leaves it held.
    ///
    /// # Errors
    /// Returns an error when another process holds the lock or the file cannot be opened.
    fn lock(&self, root: &Path) -> io::Result<Box<dyn InstallLock>>;

    /// Creates a private working directory.
    ///
    /// # Errors
    /// Returns an error when the directory cannot be created.
    fn scratch(&self) -> io::Result<Box<dyn Scratch>>;

    /// Reads a UTF-8 file, returning `None` only when it does not exist.
    ///
    /// # Errors
    /// Returns an error for any other read failure.
    fn read(&self, path: &Path) -> io::Result<Option<String>>;

    /// Atomically replaces a UTF-8 document with synced contents.
    ///
    /// # Errors
    /// Returns an error when the document cannot be written or published.
    fn write(&self, path: &Path, content: &str) -> io::Result<()>;

    /// Atomically publishes a copy of `from` at `to`. When `replace` is false the call fails
    /// if `to` already exists.
    ///
    /// # Errors
    /// Returns an error when the copy cannot be made or published.
    fn copy(&self, from: &Path, to: &Path, replace: bool) -> io::Result<()>;

    /// Removes an empty directory. A missing or non-empty directory is `Ok`.
    ///
    /// # Errors
    /// Returns an error for any other failure.
    fn prune(&self, path: &Path) -> io::Result<()>;

    /// Creates a directory, and its parents, that must not exist yet.
    ///
    /// # Errors
    /// Returns an error when the directory already exists or cannot be created.
    fn create_dir(&self, path: &Path) -> io::Result<()>;

    /// Renames a fully written staging directory to its final name. `to` must not exist.
    ///
    /// # Errors
    /// Returns an error when `to` exists or the rename fails.
    fn publish_dir(&self, from: &Path, to: &Path) -> io::Result<()>;
}
