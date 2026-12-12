use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use super::*;
use crate::application::ports::configuration::{Clock, FileStore};

/// In-memory file store; `shell` marks an existing executable path.
#[derive(Default)]
pub(crate) struct MemoryFiles {
    pub(crate) files: RefCell<BTreeMap<PathBuf, String>>,
    pub(crate) fail_copy: bool,
}

impl FileStore for MemoryFiles {
    fn read(&self, path: &Path) -> io::Result<Option<String>> {
        Ok(self.files.borrow().get(path).cloned())
    }

    fn is_file(&self, path: &Path) -> bool {
        self.files.borrow().contains_key(path)
    }

    fn write(&self, path: &Path, content: &str) -> io::Result<()> {
        self.files
            .borrow_mut()
            .insert(path.to_path_buf(), content.to_owned());
        Ok(())
    }

    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        if self.fail_copy {
            return Err(io::Error::other("denied"));
        }
        let content = self.read(from)?.unwrap_or_default();
        self.write(to, &content)
    }
}

pub(crate) struct FixedClock;

impl Clock for FixedClock {
    fn timestamp(&self) -> String {
        "2026-12-04T10:11:12Z".to_owned()
    }

    fn compact_timestamp(&self) -> String {
        "20261204T101112Z".to_owned()
    }
}

pub(crate) fn fixture() -> (MemoryFiles, ShellPath, PathBuf) {
    let root = std::env::temp_dir().join("oxide-codex-unit");
    let shell = ShellPath::new(root.join("brush").join("bash.exe"))
        .unwrap_or_else(|error| unreachable!("{error}"));
    let files = MemoryFiles::default();
    files
        .files
        .borrow_mut()
        .insert(shell.as_path().to_path_buf(), String::new());
    (files, shell, root.join("codex"))
}
