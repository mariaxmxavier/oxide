//! Locates and probes the installed Brush-based Oxide shell.
//!
//! Oxide installs `bash.exe` and the Brush engine together under `~/.oxide/bin`.

use std::path::PathBuf;

use crate::application::ports::discovery::{
    DiscoveredShell, DiscoveryError, ShellLocator, ShellProbe,
};
use crate::application::ports::execution::ShellRunner;
use crate::domain::environment::ShellPath;
use crate::domain::execution::input::ExecutionRequest;

/// Locates the installed Oxide shell and verifies its Brush version.
pub struct BrushInstall<'a> {
    runner: &'a dyn ShellRunner,
    install_root: PathBuf,
    expected_version: String,
}

impl<'a> BrushInstall<'a> {
    /// Creates the locator for the Oxide binary directory.
    #[must_use]
    pub fn new(
        runner: &'a dyn ShellRunner,
        install_root: PathBuf,
        expected_version: impl Into<String>,
    ) -> Self {
        Self {
            runner,
            install_root,
            expected_version: expected_version.into(),
        }
    }

    /// Oxide-managed `bash.exe` location.
    fn candidates(&self) -> Vec<PathBuf> {
        vec![self.install_root.join("bash.exe")]
    }
}

impl ShellLocator for BrushInstall<'_> {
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

impl ShellProbe for BrushInstall<'_> {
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
        let prefix = format!("brush {}", self.expected_version);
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
