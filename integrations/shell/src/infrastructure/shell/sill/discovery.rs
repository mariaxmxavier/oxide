//! Locates and probes the pinned Sill install under `%LOCALAPPDATA%\Oxide\sill\<version>`.
//!
//! `Install-Oxide.ps1` extracts the release zip into `<version>` and overlays the fork
//! `bash.exe` in `<version>\<shell_dir>` (`[release] shell_dir` in
//! `dependencies/sill/dependency.toml`, currently `sill`). That installer layout is checked
//! first; `<version>\bash.exe` (spec 3.2) is accepted as a fallback.

use std::path::PathBuf;

use crate::application::ports::discovery::{
    DiscoveredShell, DiscoveryError, ShellLocator, ShellProbe,
};
use crate::application::ports::execution::ShellRunner;
use crate::domain::environment::ShellPath;
use crate::domain::execution::input::ExecutionRequest;

/// Locates the pinned Sill release and verifies it with `bash.exe --version`.
pub struct SillInstall<'a> {
    runner: &'a dyn ShellRunner,
    install_root: PathBuf,
    expected_version: String,
    shell_dir: String,
}

impl<'a> SillInstall<'a> {
    /// Creates the locator. `install_root` is the parent of the versioned install directories;
    /// `shell_dir` is the directory holding `bash.exe` inside a versioned install.
    #[must_use]
    pub fn new(
        runner: &'a dyn ShellRunner,
        install_root: PathBuf,
        expected_version: impl Into<String>,
        shell_dir: impl Into<String>,
    ) -> Self {
        Self {
            runner,
            install_root,
            expected_version: expected_version.into(),
            shell_dir: shell_dir.into(),
        }
    }

    /// Candidate `bash.exe` locations, most specific (installer layout) first.
    fn candidates(&self) -> Vec<PathBuf> {
        let version_dir = self.install_root.join(&self.expected_version);
        let mut candidates = Vec::with_capacity(2);
        if !self.shell_dir.is_empty() {
            candidates.push(version_dir.join(&self.shell_dir).join("bash.exe"));
        }
        candidates.push(version_dir.join("bash.exe"));
        candidates
    }
}

impl ShellLocator for SillInstall<'_> {
    fn locate(&self) -> Result<DiscoveredShell, DiscoveryError> {
        let candidates = self.candidates();
        let Some(candidate) = candidates.iter().find(|path| path.is_file()).cloned() else {
            let searched: Vec<String> = candidates
                .iter()
                .map(|path| path.display().to_string())
                .collect();
            return Err(DiscoveryError::NotInstalled {
                version: self.expected_version.clone(),
                path: searched.join("' or '"),
            });
        };
        let path =
            ShellPath::new(candidate).map_err(|error| DiscoveryError::Probe(error.to_string()))?;
        let version = self.version(&path)?;
        Ok(DiscoveredShell {
            path,
            version,
            source: "installed".to_owned(),
        })
    }
}

impl ShellProbe for SillInstall<'_> {
    fn version(&self, shell: &ShellPath) -> Result<String, DiscoveryError> {
        let request = ExecutionRequest::new(vec!["--version".to_owned()], std::env::temp_dir());
        let output = self.runner.run(shell, &request)?;
        if !output.status.success() {
            return Err(DiscoveryError::Probe(format!(
                "--version exited with {:?}",
                output.status.code()
            )));
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let line = text.lines().next().unwrap_or_default().trim().to_owned();
        let prefix = format!("sill {}", self.expected_version);
        if line == prefix || line.starts_with(&format!("{prefix} ")) {
            Ok(line)
        } else {
            Err(DiscoveryError::VersionMismatch {
                path: shell.display(),
                expected: self.expected_version.clone(),
                actual: line,
            })
        }
    }
}
