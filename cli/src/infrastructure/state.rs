//! Filesystem-backed transactions. A single same-volume rename publishes each file.
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::fs::MetadataExt;
use std::path::Path;

use crate::application::ports::state::{InstallLock, Scratch, StateStore};
use tempfile::{NamedTempFile, TempDir};

/// Windows adapter for transactional installation state.
pub struct JsonStateStore;
impl InstallLock for File {}
impl Scratch for TempDir {
    fn path(&self) -> &Path {
        self.path()
    }
}

fn temporary_sibling(path: &Path) -> io::Result<NamedTempFile> {
    let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(dir)?;
    NamedTempFile::new_in(dir)
}
impl StateStore for JsonStateStore {
    fn check_path(&self, root: &Path, path: &Path) -> io::Result<()> {
        let relative = path.strip_prefix(root).map_err(io::Error::other)?;
        let mut component = root.to_owned();
        for part in relative.components() {
            let std::path::Component::Normal(name) = part else {
                return Err(io::ErrorKind::InvalidInput.into());
            };
            component.push(name);
            match fs::symlink_metadata(&component) {
                Ok(meta) if meta.file_attributes() & 0x0400 != 0 => {
                    return Err(io::Error::other(format!(
                        "refusing reparse point {}",
                        component.display()
                    )));
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => break,
                Err(error) => return Err(error),
                _ => {}
            }
        }
        Ok(())
    }
    fn lock(&self, root: &Path) -> io::Result<Box<dyn InstallLock>> {
        fs::create_dir_all(root)?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join("install.lock"))?;
        file.try_lock()
            .map_err(|err| io::Error::other(format!("cannot lock installation: {err}")))?;
        Ok(Box::new(file))
    }
    fn scratch(&self) -> io::Result<Box<dyn Scratch>> {
        Ok(Box::new(
            tempfile::Builder::new().prefix("oxide-").tempdir()?,
        ))
    }
    fn read(&self, path: &Path) -> io::Result<Option<String>> {
        match fs::read_to_string(path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
            other => other.map(Some),
        }
    }
    fn write(&self, path: &Path, content: &str) -> io::Result<()> {
        let mut file = temporary_sibling(path)?;
        file.write_all(content.as_bytes())?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    }
    fn copy(&self, from: &Path, to: &Path, replace: bool) -> io::Result<()> {
        let mut dest = temporary_sibling(to)?;
        io::copy(&mut File::open(from)?, &mut dest)?;
        dest.as_file().sync_all()?;
        if replace {
            dest.persist(to)?;
        } else {
            dest.persist_noclobber(to)?;
        }
        Ok(())
    }
    fn prune(&self, path: &Path) -> io::Result<()> {
        match fs::remove_dir(path) {
            Err(err)
                if matches!(
                    err.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::DirectoryNotEmpty
                ) =>
            {
                Ok(())
            }
            result => result,
        }
    }
    fn create_dir(&self, path: &Path) -> io::Result<()> {
        fs::create_dir_all(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        fs::create_dir(path)
    }
    fn publish_dir(&self, from: &Path, to: &Path) -> io::Result<()> {
        if to.exists() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{} already exists", to.display()),
            ));
        }
        fs::rename(from, to)
    }
}
