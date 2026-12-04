//! `StdFileSystem`: file operations, symbolic and hard links.

use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use crate::application::ports::filesystem::{FileSystem, FsError};

/// Windows error code for a missing `SeCreateSymbolicLinkPrivilege` (Developer Mode off, not elevated).
const ERROR_PRIVILEGE_NOT_HELD: i32 = 1314;

/// Standard-library file system adapter. Removal of a missing path is `Ok`.
#[derive(Debug, Default, Clone, Copy)]
pub struct StdFileSystem;

impl FileSystem for StdFileSystem {
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn create_dir_all(&self, path: &Path) -> Result<(), FsError> {
        fs::create_dir_all(path).map_err(|error| io_error(path, &error))
    }

    fn create_empty_file(&self, path: &Path) -> Result<(), FsError> {
        if path.exists() {
            return Ok(());
        }
        ensure_parent(path)?;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map(|_| ())
            .map_err(|error| io_error(path, &error))
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), FsError> {
        ensure_parent(to)?;
        fs::rename(from, to).map_err(|error| io_error(to, &error))
    }

    fn copy(&self, from: &Path, to: &Path) -> Result<u64, FsError> {
        ensure_parent(to)?;
        fs::copy(from, to).map_err(|error| io_error(to, &error))
    }

    fn remove_file(&self, path: &Path) -> Result<(), FsError> {
        let metadata = match fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(io_error(path, &error)),
        };
        // A directory symbolic link is removed with `remove_dir`, not `remove_file`.
        let result = if metadata.is_dir() {
            fs::remove_dir(path)
        } else {
            fs::remove_file(path)
        };
        result.map_err(|error| io_error(path, &error))
    }

    fn remove_dir_all(&self, path: &Path) -> Result<(), FsError> {
        let metadata = match fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(io_error(path, &error)),
        };
        let result = if metadata.is_dir() {
            fs::remove_dir_all(path)
        } else {
            fs::remove_file(path)
        };
        result.map_err(|error| io_error(path, &error))
    }

    fn symlink_file(&self, target: &Path, link: &Path) -> Result<(), FsError> {
        ensure_parent(link)?;
        std::os::windows::fs::symlink_file(target, link).map_err(|error| {
            if error.raw_os_error() == Some(ERROR_PRIVILEGE_NOT_HELD) {
                FsError::LinkPrivilege {
                    path: link.to_path_buf(),
                }
            } else {
                io_error(link, &error)
            }
        })
    }

    fn hard_link(&self, target: &Path, link: &Path) -> Result<(), FsError> {
        ensure_parent(link)?;
        fs::hard_link(target, link).map_err(|error| io_error(link, &error))
    }

    fn read_link(&self, path: &Path) -> Option<PathBuf> {
        let metadata = fs::symlink_metadata(path).ok()?;
        if !metadata.file_type().is_symlink() {
            return None;
        }
        fs::read_link(path).ok()
    }

    fn file_len(&self, path: &Path) -> Option<u64> {
        fs::metadata(path)
            .ok()
            .filter(fs::Metadata::is_file)
            .map(|metadata| metadata.len())
    }

    fn list_dirs(&self, path: &Path) -> Result<Vec<PathBuf>, FsError> {
        if !path.exists() {
            return Ok(Vec::new());
        }
        let entries = fs::read_dir(path).map_err(|error| io_error(path, &error))?;
        let mut dirs = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| io_error(path, &error))?;
            let child = entry.path();
            if child.is_dir() {
                dirs.push(child);
            }
        }
        dirs.sort();
        Ok(dirs)
    }
}

/// Creates the parent directory of `path` when it has one.
fn ensure_parent(path: &Path) -> Result<(), FsError> {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => {
            fs::create_dir_all(parent).map_err(|error| io_error(parent, &error))
        }
        _ => Ok(()),
    }
}

/// Wraps an operating system error with the path it concerns.
fn io_error(path: &Path, error: &io::Error) -> FsError {
    FsError::Io {
        path: path.to_path_buf(),
        reason: error.to_string(),
    }
}
