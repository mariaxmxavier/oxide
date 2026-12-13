//! User-environment access for the shell doctors: reads and writes one `User` scope variable.
//! Production goes through `pwsh` (PowerShell 7). A file-backed store stands in for it in
//! tests, so they never touch the real user environment.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Reads and writes one user environment variable.
pub trait VariableStore {
    /// Returns the user value, empty when unset, or `None` when it cannot be read.
    fn read(&self) -> Option<String>;
    /// Replaces the user value; returns `false` when the write failed.
    fn write(&self, value: &str) -> bool;
}

/// Name of the variable carried into PowerShell, so no quoting is needed on the command line.
const NAME_VARIABLE: &str = "OXIDE_DOCTOR_NAME";
/// Name of the variable carrying the new value into PowerShell.
const VALUE_VARIABLE: &str = "OXIDE_DOCTOR_VALUE";
const READ_SCRIPT: &str = "[Environment]::GetEnvironmentVariable($env:OXIDE_DOCTOR_NAME,'User')";
const WRITE_SCRIPT: &str =
    "[Environment]::SetEnvironmentVariable($env:OXIDE_DOCTOR_NAME,$env:OXIDE_DOCTOR_VALUE,'User')";

/// PowerShell 7 program that reads and writes the variable. Windows PowerShell 5.1 is not
/// supported.
const POWERSHELL: &str = "pwsh";

/// A variable in the Windows `User` scope, read and written through `pwsh` (PowerShell 7).
pub struct UserEnvironmentVariable {
    /// Variable name, for example `CLAUDE_CODE_GIT_BASH_PATH`.
    pub name: &'static str,
}

impl UserEnvironmentVariable {
    fn read_command(&self) -> Command {
        let mut command = Command::new(POWERSHELL);
        command
            .args(["-NoProfile", "-NonInteractive", "-Command", READ_SCRIPT])
            .env(NAME_VARIABLE, self.name);
        command
    }

    fn write_command(&self, value: &str) -> Command {
        let mut command = Command::new(POWERSHELL);
        command
            .args(["-NoProfile", "-NonInteractive", "-Command", WRITE_SCRIPT])
            .env(NAME_VARIABLE, self.name)
            .env(VALUE_VARIABLE, value);
        command
    }
}

impl VariableStore for UserEnvironmentVariable {
    fn read(&self) -> Option<String> {
        let output = self
            .read_command()
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        Some(
            String::from_utf8_lossy(&output.stdout)
                .trim_end_matches(['\r', '\n'])
                .to_owned(),
        )
    }

    fn write(&self, value: &str) -> bool {
        // PowerShell output must not reach the doctor's stdout (one JSON object) or stderr (one
        // line), so both streams are discarded.
        self.write_command(value)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }
}

/// A file that stands in for the variable. A missing file reads as unset.
pub struct FileVariable {
    /// File holding the value.
    pub path: PathBuf,
}

impl VariableStore for FileVariable {
    fn read(&self) -> Option<String> {
        match fs::read_to_string(&self.path) {
            Ok(text) => Some(text),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Some(String::new()),
            Err(_) => None,
        }
    }

    fn write(&self, value: &str) -> bool {
        fs::write(&self.path, value).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::UserEnvironmentVariable;

    fn variable() -> UserEnvironmentVariable {
        UserEnvironmentVariable {
            name: "CLAUDE_CODE_GIT_BASH_PATH",
        }
    }

    #[test]
    fn read_launches_pwsh_seven() {
        let command = variable().read_command();
        assert_eq!(command.get_program(), OsStr::new("pwsh"));
    }

    #[test]
    fn write_launches_pwsh_seven() {
        let command = variable().write_command("C:\\bin\\bash.exe");
        assert_eq!(command.get_program(), OsStr::new("pwsh"));
    }
}
