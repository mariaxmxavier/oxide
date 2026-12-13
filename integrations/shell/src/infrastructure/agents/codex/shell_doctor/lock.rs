//! Exclusive lock for `doctor --fix`, so concurrent Codex `SessionStart` hooks (or an install
//! running at the same time) do not race on `config.toml` or the PATH.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

/// File name of the lock inside `~/.oxide`.
const LOCK_FILE: &str = "doctor.lock";
/// A lock older than this is left by a crashed run and is taken over.
const STALE_AFTER: Duration = Duration::from_secs(60);
/// How long a second run waits for the lock before giving up.
const WAIT: Duration = Duration::from_secs(10);
/// Interval between attempts to take the lock.
const POLL: Duration = Duration::from_millis(100);

/// Held for the duration of a `doctor --fix` run; removed on drop.
#[derive(Debug)]
pub struct DoctorLock {
    path: PathBuf,
}

impl DoctorLock {
    /// Takes `<oxide_home>/doctor.lock` with exclusive create, waiting briefly for a holder.
    ///
    /// # Errors
    /// Returns `TimedOut` when another live run keeps the lock past the wait limit, or the
    /// underlying I/O error when the lock file cannot be created.
    pub fn acquire(oxide_home: &Path) -> io::Result<Self> {
        fs::create_dir_all(oxide_home)?;
        let path = oxide_home.join(LOCK_FILE);
        let deadline = SystemTime::now() + WAIT;
        loop {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    let _ = writeln!(file, "{}", std::process::id());
                    return Ok(Self { path });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    if is_stale(&path) {
                        let _ = fs::remove_file(&path);
                        continue;
                    }
                    if SystemTime::now() >= deadline {
                        return Err(io::Error::new(
                            io::ErrorKind::TimedOut,
                            format!("another doctor run holds {}", path.display()),
                        ));
                    }
                    thread::sleep(POLL);
                }
                Err(error) => return Err(error),
            }
        }
    }
}

impl Drop for DoctorLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn is_stale(path: &Path) -> bool {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .is_some_and(|age| age > STALE_AFTER)
}

#[cfg(test)]
#[path = "../../../../../tests/infrastructure/agents/codex/shell_doctor/lock.rs"]
mod tests;
