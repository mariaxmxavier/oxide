//! JSONL installation log (`JsonlInstallLog`) and system clock (`SystemClock`).
//!
//! Each record is one JSON object per line with keys in the order fixed by
//! `docs/architecture/oxide-install.md` section 3. The adapter adds `ts` and `component`.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::application::ports::log::{Clock, InstallLog, LogError, LogRecord};

/// Component name written to every record.
const COMPONENT: &str = "installation";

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
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&record.path)
            .map_err(|err| error(&record.path, &err.to_string()))?;
        writeln!(file, "{line}").map_err(|err| error(&record.path, &err.to_string()))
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
