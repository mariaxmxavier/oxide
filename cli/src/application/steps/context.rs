//! Per-run context shared by every step: the resolved layout, lazily loaded pins and
//! helpers that run child processes and hash files through the ports.

use std::cell::OnceCell;
use std::path::{Path, PathBuf};

use crate::application::ports::Ports;
use crate::application::ports::runner::CommandSpec;
use crate::domain::layout::Layout;
use crate::domain::options::Options;
use crate::domain::pins::Pins;

/// Bundled shell helper, built from the repository root and installed in `~/.oxide/bin`.
pub const OXIDE_SHELL: &str = "oxide-shell.exe";

/// Step-scoped state. Pins and the repository root are read at most once per run.
pub struct Context<'a> {
    /// Ports used by the steps.
    pub ports: &'a Ports<'a>,
    /// Options of this run.
    pub options: &'a Options,
    /// Resolved install layout (`--home`, `--local-app-data` or the environment).
    pub layout: Layout,
    pins: OnceCell<Pins>,
    repo_root: OnceCell<PathBuf>,
    /// Prefer the installation's recorded pins, used by uninstall outside a checkout.
    prefer_installed_pins: bool,
}

impl<'a> Context<'a> {
    /// Resolves the layout from the overrides, falling back to `USERPROFILE` and `LOCALAPPDATA`.
    ///
    /// # Errors
    /// Returns a message naming the missing variable or flag.
    pub fn new(
        ports: &'a Ports<'a>,
        options: &'a Options,
        prefer_installed_pins: bool,
    ) -> Result<Self, String> {
        let home = match &options.home {
            Some(home) => home.clone(),
            None => env_dir(ports, "USERPROFILE", "--home")?,
        };
        let local_app_data = match &options.local_app_data {
            Some(dir) => dir.clone(),
            None => env_dir(ports, "LOCALAPPDATA", "--local-app-data")?,
        };
        Ok(Self {
            ports,
            options,
            layout: Layout {
                home,
                local_app_data,
            },
            pins: OnceCell::new(),
            repo_root: OnceCell::new(),
            prefer_installed_pins,
        })
    }

    /// Pins from both `dependency.toml` files, loaded on first use.
    ///
    /// # Errors
    /// Returns the manifest error when the repository root or a manifest is unreadable.
    pub fn pins(&self) -> Result<&Pins, String> {
        if let Some(pins) = self.pins.get() {
            return Ok(pins);
        }
        let state_path = self.layout.pins_file();
        let loaded = if self.prefer_installed_pins && self.ports.fs.exists(&state_path) {
            self.ports
                .state
                .read_pins(&state_path)
                .map_err(|e| e.to_string())?
        } else {
            let root = self.repo_root()?;
            self.ports
                .manifests
                .load_pins(root)
                .map_err(|e| e.to_string())?
        };
        Ok(self.pins.get_or_init(|| loaded))
    }

    /// Persists the manifest pins for later uninstall runs.
    pub fn persist_pins(&self) -> Result<(), String> {
        let pins = self.pins()?;
        self.ports
            .state
            .write_pins(&self.layout.pins_file(), pins)
            .map_err(|e| e.to_string())
    }

    /// During installation, only reuse a Sill build recorded for the same fork commit.
    /// Read-only status already resolves the installed pin as its source of truth.
    pub fn can_reuse_sill_build(&self, fork_commit: &str) -> bool {
        self.prefer_installed_pins
            || installed_sill_commit_matches(
                self.ports
                    .state
                    .read_pins(&self.layout.pins_file())
                    .ok()
                    .map(|pins| pins.sill.fork_commit)
                    .as_deref(),
                fork_commit,
            )
    }

    /// Repository root (nearest `[workspace]` above the working directory), found once.
    ///
    /// # Errors
    /// Returns the manifest error when no repository root is found.
    pub fn repo_root(&self) -> Result<&Path, String> {
        if let Some(root) = self.repo_root.get() {
            return Ok(root.as_path());
        }
        let root = self
            .ports
            .manifests
            .repo_root()
            .map_err(|e| e.to_string())?;
        Ok(self.repo_root.get_or_init(|| root).as_path())
    }

    /// Fork checkout: `--source` when given, else `<lad>/Oxide/src/sill`.
    #[must_use]
    pub fn source_dir(&self) -> PathBuf {
        self.options
            .source
            .clone()
            .unwrap_or_else(|| self.layout.default_source_dir())
    }

    /// `<lad>/Oxide/sill/<version>` for the pinned Sill version.
    ///
    /// # Errors
    /// Returns the pin error when the manifests cannot be read.
    pub fn sill_version_dir(&self) -> Result<PathBuf, String> {
        let version = &self.pins()?.sill.version;
        if !safe_component(version) {
            return Err("Sill pin version is not a safe directory name".to_owned());
        }
        Ok(self.layout.sill_version_dir(version))
    }

    /// Directory of the extracted shell inside the version directory (`[release] shell_dir`).
    ///
    /// # Errors
    /// Returns the pin error when the manifests cannot be read.
    pub fn sill_shell_dir(&self) -> Result<PathBuf, String> {
        let shell_dir = &self.pins()?.sill.shell_dir;
        if !safe_component(shell_dir) {
            return Err("Sill pin shell_dir is not a safe directory name".to_owned());
        }
        Ok(self.sill_version_dir()?.join(shell_dir))
    }

    /// Archive path under the pinned Sill version directory.
    ///
    /// # Errors
    /// Returns the pin error when the archive name is unsafe.
    pub fn sill_asset_path(&self) -> Result<PathBuf, String> {
        let asset = &self.pins()?.sill.asset;
        if !safe_component(asset) {
            return Err("Sill pin asset is not a safe file name".to_owned());
        }
        Ok(self.sill_version_dir()?.join(asset))
    }

    /// Installed `bash.exe` under the Sill shell directory.
    ///
    /// # Errors
    /// Returns the pin error when the manifests cannot be read.
    pub fn installed_bash(&self) -> Result<PathBuf, String> {
        let version_dir = self.sill_version_dir()?;
        Ok(Layout::sill_bash(
            &version_dir,
            &self.pins()?.sill.shell_dir,
        ))
    }

    /// `bash.exe` built by the fork checkout (`target/release/bash.exe`).
    #[must_use]
    pub fn fork_bash(&self) -> PathBuf {
        self.source_dir()
            .join("target")
            .join("release")
            .join("bash.exe")
    }

    /// `~/.oxide/bin/oxide-shell.exe`, the helper every configure and verify step runs.
    #[must_use]
    pub fn oxide_shell(&self) -> PathBuf {
        self.layout.bin_dir().join(OXIDE_SHELL)
    }

    /// Runs a child process, collecting its output lines and forwarding each to `on_line`.
    ///
    /// # Errors
    /// Returns a message only when the process cannot start.
    pub fn run(
        &self,
        spec: &CommandSpec,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<(i32, Vec<String>), String> {
        let mut lines = Vec::new();
        let code = self
            .ports
            .runner
            .run(spec, &mut |line: &str| {
                lines.push(line.to_owned());
                on_line(line);
            })
            .map_err(|e| e.to_string())?;
        Ok((code, lines))
    }

    /// Lowercase SHA-256 of `path`.
    ///
    /// # Errors
    /// Returns the tool error when the file cannot be read.
    pub fn sha256(&self, path: &Path) -> Result<String, String> {
        self.ports
            .downloader
            .sha256(path)
            .map_err(|e| e.to_string())
    }

    /// True when `path` hashes to `expected` (case-insensitive).
    #[must_use]
    pub fn hash_eq(&self, path: &Path, expected: &str) -> bool {
        self.sha256(path)
            .is_ok_and(|h| h.eq_ignore_ascii_case(expected))
    }

    /// True when both files exist and hash to the same value.
    #[must_use]
    pub fn same_file(&self, a: &Path, b: &Path) -> bool {
        match (self.sha256(a), self.sha256(b)) {
            (Ok(x), Ok(y)) => x == y,
            _ => false,
        }
    }
}

/// Accepts a single conservative directory component, excluding Windows drive/ADS syntax.
fn safe_component(value: &str) -> bool {
    !value.is_empty()
        && value != "."
        && value != ".."
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_'))
}

/// Reads an environment variable that must name a directory.
fn env_dir(ports: &Ports<'_>, var: &str, flag: &str) -> Result<PathBuf, String> {
    ports
        .env
        .process_var(var)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| format!("{var} is not set; pass {flag}"))
}

/// Builds a child process spec without a shell.
#[must_use]
pub fn command(program: &str, args: Vec<String>, cwd: Option<PathBuf>) -> CommandSpec {
    CommandSpec {
        program: program.to_owned(),
        args,
        cwd,
        env: Vec::new(),
    }
}

/// Builds a `git.exe` command that never prompts for credentials.
#[must_use]
pub fn git_spec(args: Vec<String>, cwd: Option<PathBuf>) -> CommandSpec {
    CommandSpec {
        program: "git.exe".to_owned(),
        args,
        cwd,
        env: vec![
            ("GIT_TERMINAL_PROMPT".to_owned(), "0".to_owned()),
            ("GCM_INTERACTIVE".to_owned(), "Never".to_owned()),
        ],
    }
}

/// `Satisfied` when `condition` holds, else `Missing(reason)`.
#[must_use]
pub fn satisfied_if(condition: bool, reason: &str) -> crate::domain::plan::StepCheck {
    use crate::domain::plan::StepCheck;
    if condition {
        StepCheck::Satisfied
    } else {
        StepCheck::Missing(reason.to_owned())
    }
}

/// True when a tool message says a file is held open by another process.
#[must_use]
pub fn is_locked(text: &str) -> bool {
    [
        "os error 32",
        "os error 5",
        "being used by another process",
        "Access is denied",
    ]
    .iter()
    .any(|needle| text.contains(needle))
}

/// Converts any displayable error into the `String` used by step bodies.
#[must_use]
pub fn text<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}

fn installed_sill_commit_matches(installed: Option<&str>, fork_commit: &str) -> bool {
    installed.is_some_and(|installed| installed.eq_ignore_ascii_case(fork_commit))
}

#[cfg(test)]
mod tests {
    use super::{installed_sill_commit_matches, safe_component};

    #[test]
    fn a_sill_upgrade_cannot_reuse_a_build_for_an_old_or_unknown_pin() {
        assert!(!installed_sill_commit_matches(None, "abc123"));
        assert!(!installed_sill_commit_matches(Some("abc123"), "def456"));
        assert!(installed_sill_commit_matches(Some("abc123"), "ABC123"));
    }

    #[test]
    fn safe_component_rejects_path_and_ads_syntax() {
        for value in [
            "",
            ".",
            "..",
            "../outside",
            r"..\outside",
            "C:outside",
            "a:b",
        ] {
            assert!(
                !safe_component(value),
                "accepted unsafe component {value:?}"
            );
        }
        assert!(safe_component("0.6.4"));
        assert!(safe_component("sill-windows-x64.zip"));
    }
}
