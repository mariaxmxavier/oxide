//! Filesystem adapters: file store and JSONL log sink.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use crate::application::ports::configuration::{FileStore, LogRecord, LogSink, LogStream};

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
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(directory.join(stream.file_name()))?;
        let line = serde_json::json!({
            "ts": record.ts,
            "component": record.component,
            "command": record.command,
            "outcome": record.outcome,
            "detail": record.detail,
        });
        writeln!(file, "{line}")
    }
}
