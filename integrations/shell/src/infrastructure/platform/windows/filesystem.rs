//! Filesystem adapters: file store and JSONL log sink.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use crate::application::ports::configuration::{FileStore, LogRecord, LogSink, LogStream};

const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;
const LOG_BACKUPS: usize = 3;

/// `FileStore` backed by `std::fs`.
pub struct StdFileStore;

impl FileStore for StdFileStore {
    fn read(&self, path: &Path) -> io::Result<Option<String>> {
        match fs::read_to_string(path) {
            Ok(content) => Ok(Some(content)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn write(&self, path: &Path, content: &str) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, content)
    }

    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        fs::copy(from, to).map(|_| ())
    }
}

/// Appends one JSON object per line to `<log-dir>/oxide/<stream>`.
pub struct JsonlLogSink;

impl LogSink for JsonlLogSink {
    fn append(&self, log_dir: &Path, stream: LogStream, record: &LogRecord) -> io::Result<()> {
        let directory = log_dir.join("oxide");
        fs::create_dir_all(&directory)?;
        let path = directory.join(stream.file_name());
        let rotation_error = rotate_if_needed(&path, MAX_LOG_BYTES, LOG_BACKUPS).err();
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        let line = serde_json::json!({
            "ts": record.ts,
            "component": record.component,
            "command": record.command,
            "outcome": record.outcome,
            "detail": record.detail,
        });
        writeln!(file, "{line}")?;
        rotation_error.map_or(Ok(()), Err)
    }
}

fn rotate_if_needed(path: &Path, maximum_bytes: u64, backups: usize) -> io::Result<()> {
    let Ok(metadata) = fs::metadata(path) else {
        return Ok(());
    };
    if metadata.len() < maximum_bytes || backups == 0 {
        return Ok(());
    }
    for index in (1..backups).rev() {
        let source = rotated_path(path, index);
        if !source.exists() {
            continue;
        }
        let destination = rotated_path(path, index + 1);
        if destination.exists() {
            fs::remove_file(&destination)?;
        }
        fs::rename(source, destination)?;
    }
    fs::rename(path, rotated_path(path, 1))
}

fn rotated_path(path: &Path, index: usize) -> std::path::PathBuf {
    if index == 0 {
        path.to_path_buf()
    } else {
        let mut name = path.as_os_str().to_os_string();
        name.push(format!(".{index}"));
        std::path::PathBuf::from(name)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::rotate_if_needed;

    #[test]
    fn rotates_current_log_and_retains_configured_backup_count()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory =
            std::env::temp_dir().join(format!("oxide-shell-log-rotation-{}", std::process::id()));
        fs::create_dir_all(&directory)?;
        let path = directory.join("installation.jsonl");
        fs::write(&path, "current")?;
        fs::write(backup_path(&path, 1), "one")?;
        fs::write(backup_path(&path, 2), "two")?;
        fs::write(backup_path(&path, 3), "three")?;

        rotate_if_needed(&path, 1, 3)?;

        assert!(!path.exists());
        assert_eq!(fs::read_to_string(backup_path(&path, 1))?, "current");
        assert_eq!(fs::read_to_string(backup_path(&path, 2))?, "one");
        assert_eq!(fs::read_to_string(backup_path(&path, 3))?, "two");
        assert!(!backup_path(&path, 4).exists());
        fs::remove_dir_all(directory)?;
        Ok(())
    }

    fn backup_path(path: &Path, index: usize) -> PathBuf {
        PathBuf::from(format!("{}.{index}", path.display()))
    }
}
