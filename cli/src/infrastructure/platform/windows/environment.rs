//! `PowerShellEnvironment`: user-scope environment variables through `pwsh`.
//!
//! Names and values reach PowerShell only as child environment variables, never as
//! interpolated script text. Output comes back as hex-encoded UTF-8 behind a fixed marker, so
//! console encoding and stray warning lines cannot corrupt a value. The script edits the
//! `HKCU\Environment` key directly instead of calling `[Environment]::SetEnvironmentVariable`,
//! which would flatten a `REG_EXPAND_SZ` user `Path` into literal text. Changes are not
//! broadcast, so terminals must be restarted to see them.

use crate::application::ports::environment::{EnvError, Environment};
use crate::application::ports::runner::{CommandSpec, Runner};

use super::process::ProcessRunner;

/// Line prefix for a present value; the rest is hex-encoded UTF-8.
const VALUE_PREFIX: &str = "oxide-hex:";
/// Line printed when the user variable does not exist.
const ABSENT_LINE: &str = "oxide-absent";
/// PowerShell program name, resolved through `PATH`.
const PWSH: &str = "pwsh";

/// Reads and writes user environment variables by running `pwsh`.
#[derive(Debug, Default, Clone, Copy)]
pub struct PowerShellEnvironment {
    runner: ProcessRunner,
}

impl PowerShellEnvironment {
    /// Creates an adapter that runs `pwsh` through [`ProcessRunner`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Runs one fixed script with the given child environment and returns its output lines.
    fn run_script(
        self,
        script: &str,
        name: &str,
        action: &'static str,
        env: Vec<(String, String)>,
    ) -> Result<Vec<String>, EnvError> {
        let spec = CommandSpec {
            program: PWSH.to_owned(),
            args: [
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                script,
            ]
            .into_iter()
            .map(str::to_owned)
            .collect(),
            cwd: None,
            env,
            inherit_stdio: false,
        };
        let mut lines = Vec::new();
        let code = self
            .runner
            .run(&spec, &mut |line: &str| lines.push(line.to_owned()))
            .map_err(|error| env_error(action, name, error.to_string()))?;
        if code != 0 {
            let reason = lines
                .iter()
                .rev()
                .find(|line| !line.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| format!("pwsh exited with code {code}"));
            return Err(env_error(action, name, reason));
        }
        Ok(lines)
    }
}

impl Environment for PowerShellEnvironment {
    fn process_var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }

    fn get_user(&self, name: &str) -> Result<Option<String>, EnvError> {
        let lines = self.run_script(
            READ_SCRIPT,
            name,
            "read",
            vec![env_pair("OXIDE_ENV_NAME", name)],
        )?;
        for line in &lines {
            if line == ABSENT_LINE {
                return Ok(None);
            }
            if let Some(hex) = line.strip_prefix(VALUE_PREFIX) {
                return decode_hex(hex)
                    .map(Some)
                    .ok_or_else(|| env_error("read", name, "pwsh returned a malformed value"));
            }
        }
        Err(env_error("read", name, "pwsh returned no value line"))
    }

    fn set_user(&self, name: &str, value: Option<&str>) -> Result<(), EnvError> {
        let mut env = vec![env_pair("OXIDE_ENV_NAME", name)];
        match value {
            Some(value) => {
                env.push(env_pair("OXIDE_ENV_ACTION", "set"));
                env.push(env_pair("OXIDE_ENV_VALUE", value));
            }
            None => env.push(env_pair("OXIDE_ENV_ACTION", "remove")),
        }
        self.run_script(WRITE_SCRIPT, name, "write", env)
            .map(|_| ())
    }
}

/// Prints `oxide-absent` or `oxide-hex:<hex of UTF-8 value>` for `OXIDE_ENV_NAME`.
const READ_SCRIPT: &str = "$ErrorActionPreference = 'Stop'; try { $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment'); $value = $null; if ($null -ne $key) { $value = $key.GetValue($env:OXIDE_ENV_NAME, $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames); $key.Close() }; if ($null -eq $value) { [Console]::Out.WriteLine('oxide-absent') } else { [Console]::Out.WriteLine('oxide-hex:' + [BitConverter]::ToString([Text.Encoding]::UTF8.GetBytes([string]$value)).Replace('-', '')) } } catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }";

/// Writes `OXIDE_ENV_VALUE` under `OXIDE_ENV_NAME`, or deletes it when `OXIDE_ENV_ACTION` is `remove`.
const WRITE_SCRIPT: &str = "$ErrorActionPreference = 'Stop'; try { $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true); if ($env:OXIDE_ENV_ACTION -eq 'remove') { $key.DeleteValue($env:OXIDE_ENV_NAME, $false) } else { $kind = [Microsoft.Win32.RegistryValueKind]::String; if ($env:OXIDE_ENV_NAME -eq 'Path') { $kind = [Microsoft.Win32.RegistryValueKind]::ExpandString }; $key.SetValue($env:OXIDE_ENV_NAME, $env:OXIDE_ENV_VALUE, $kind) }; $key.Close() } catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }";

/// Builds one child environment entry.
fn env_pair(name: &str, value: &str) -> (String, String) {
    (name.to_owned(), value.to_owned())
}

/// Builds an [`EnvError`] for `action` on `name`.
fn env_error(action: &'static str, name: &str, reason: impl Into<String>) -> EnvError {
    EnvError {
        action,
        name: name.to_owned(),
        reason: reason.into(),
    }
}

/// Decodes hex text into a UTF-8 string; `None` for odd length, non-hex or invalid UTF-8.
fn decode_hex(text: &str) -> Option<String> {
    let digits = text.as_bytes();
    if !digits.len().is_multiple_of(2) {
        return None;
    }
    let (pairs, remainder) = digits.as_chunks::<2>();
    if !remainder.is_empty() {
        return None;
    }
    let bytes = pairs
        .iter()
        .map(|[high, low]| Some((hex_digit(*high)? << 4) | hex_digit(*low)?))
        .collect::<Option<Vec<u8>>>()?;
    String::from_utf8(bytes).ok()
}

/// Value of one ASCII hex digit.
fn hex_digit(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        b'A'..=b'F' => Some(digit - b'A' + 10),
        _ => None,
    }
}
