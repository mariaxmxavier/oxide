//! JSONL installation log (`JsonlInstallLog`) and system clock (`SystemClock`).
//!
//! Each record is one JSON object per line with keys in the order fixed by
//! `docs/architecture/oxide-install.md` section 3. The adapter adds `ts` and `component`.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::application::ports::log::{Clock, InstallLog, LogError, LogRecord};

/// Component name written to every record.
const COMPONENT: &str = "installation";
/// Maximum active Oxide JSONL file size before it is moved to a backup.
const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;
/// Number of numbered historical log files retained beside the active file.
const LOG_BACKUPS: usize = 3;

/// Appends installation records to one JSONL file.
pub struct JsonlInstallLog<'a> {
    clock: &'a dyn Clock,
}

impl<'a> JsonlInstallLog<'a> {
    /// Creates a log that appends each record to `LogRecord::path` and stamps it with `clock`.
    #[must_use]
    pub const fn new(clock: &'a dyn Clock) -> Self {
        Self { clock }
    }
}

impl InstallLog for JsonlInstallLog<'_> {
    fn append(&self, record: &LogRecord) -> Result<(), LogError> {
        let line = format!(
            "{{\"ts\":{},\"component\":{},\"command\":{},\"outcome\":{},\"detail\":{}}}",
            json_string(&self.clock.now_rfc3339_millis()),
            json_string(COMPONENT),
            json_string(record.command),
            json_string(record.outcome),
            json_string(&record.detail),
        );
        if let Some(parent) = record.path.parent() {
            fs::create_dir_all(parent).map_err(|err| error(&record.path, &err.to_string()))?;
        }
        let rotation_error = rotate_if_needed(&record.path, MAX_LOG_BYTES, LOG_BACKUPS).err();
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&record.path)
            .map_err(|err| error(&record.path, &err.to_string()))?;
        writeln!(file, "{line}").map_err(|err| error(&record.path, &err.to_string()))?;
        rotation_error.map_or(Ok(()), |err| Err(error(&record.path, &err.to_string())))
    }
}

/// Moves an oversized active log and its backups up one numbered slot.
fn rotate_if_needed(path: &std::path::Path, maximum_bytes: u64, backups: usize) -> io::Result<()> {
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
    let first_backup = rotated_path(path, 1);
    fs::rename(path, first_backup)
}

/// Returns a numbered backup path, with index zero representing the active file.
fn rotated_path(path: &std::path::Path, index: usize) -> std::path::PathBuf {
    if index == 0 {
        path.to_path_buf()
    } else {
        let mut name = path.as_os_str().to_os_string();
        name.push(format!(".{index}"));
        std::path::PathBuf::from(name)
    }
}

/// Builds a [`LogError`] that names the log file.
fn error(path: &std::path::Path, reason: &str) -> LogError {
    LogError(format!("{}: {reason}", path.display()))
}

/// Renders `text` as a JSON string literal with escaping.
fn json_string(text: &str) -> String {
    Value::String(text.to_string()).to_string()
}

/// Reads the operating system clock in UTC.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_rfc3339_millis(&self) -> String {
        let since_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO);
        let millis = i64::try_from(since_epoch.as_millis()).unwrap_or(0);
        format_rfc3339_millis(millis)
    }
}

/// Formats milliseconds since the Unix epoch as `yyyy-MM-ddTHH:mm:ss.fffZ`.
fn format_rfc3339_millis(millis: i64) -> String {
    let days = millis.div_euclid(86_400_000);
    let in_day = millis.rem_euclid(86_400_000);
    let (year, month, day) = civil_from_days(days);
    let hour = in_day / 3_600_000;
    let minute = in_day % 3_600_000 / 60_000;
    let second = in_day % 60_000 / 1_000;
    let ms = in_day % 1_000;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{ms:03}Z")
}

/// Converts days since 1970-01-01 to a proleptic Gregorian (year, month, day).
///
/// Howard Hinnant's `civil_from_days` algorithm, integer arithmetic only.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::rotate_if_needed;

    #[test]
    fn rotation_moves_oldest_file_through_numbered_backups()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory =
            std::env::temp_dir().join(format!("oxide-log-rotation-{}", std::process::id()));
        fs::create_dir_all(&directory)?;
        let path = directory.join("installation.jsonl");
        fs::write(&path, "current")?;
        fs::write(backup_path(&path, 1), "one")?;
        fs::write(backup_path(&path, 2), "two")?;
        fs::write(backup_path(&path, 3), "three")?;

        rotate_if_needed(&path, 1, 3)?;

        assert!(!path.exists());
        assert_eq!(
            fs::read_to_string(backup_path(&path, 1)).map_err(|e| format!("backup 1: {e}"))?,
            "current"
        );
        assert_eq!(
            fs::read_to_string(backup_path(&path, 2)).map_err(|e| format!("backup 2: {e}"))?,
            "one"
        );
        assert_eq!(
            fs::read_to_string(backup_path(&path, 3)).map_err(|e| format!("backup 3: {e}"))?,
            "two"
        );
        assert!(!backup_path(&path, 4).exists());
        fs::remove_dir_all(&directory).map_err(|e| format!("remove temp directory: {e}"))?;
        Ok(())
    }

    #[test]
    fn rotation_keeps_current_file_when_below_limit() -> Result<(), Box<dyn std::error::Error>> {
        let directory =
            std::env::temp_dir().join(format!("oxide-log-small-{}", std::process::id()));
        fs::create_dir_all(&directory)?;
        let path = directory.join("installation.jsonl");
        fs::write(&path, "short")?;

        rotate_if_needed(&path, 6, 3)?;

        assert_eq!(fs::read_to_string(&path)?, "short");
        assert!(!backup_path(&path, 1).exists());
        fs::remove_dir_all(directory)?;
        Ok(())
    }

    fn backup_path(path: &Path, index: usize) -> std::path::PathBuf {
        std::path::PathBuf::from(format!("{}.{}", path.display(), index))
    }
}
