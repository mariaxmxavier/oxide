//! Install layout: every path under `<home>/.oxide` and `<local-app-data>/Oxide`.

use std::path::{Path, PathBuf};

/// rtk installer helper, built from the repository root and installed in `~/.oxide/bin`.
pub const OXIDE_RTK: &str = "oxide-rtk.exe";

/// rtk binary, installed in `~/.oxide/bin` by `oxide-rtk install`.
pub const RTK: &str = "rtk.exe";

/// Resolved base directories for one run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// Base for `.oxide` (`--home` or `%USERPROFILE%`).
    pub home: PathBuf,
    /// Base for `Oxide` (`--local-app-data` or `%LOCALAPPDATA%`).
    pub local_app_data: PathBuf,
}

impl Layout {
    /// `<home>/.oxide`.
    #[must_use]
    pub fn oxide_dir(&self) -> PathBuf {
        self.home.join(".oxide")
    }

    /// `<home>/.oxide/bin`.
    #[must_use]
    pub fn bin_dir(&self) -> PathBuf {
        self.oxide_dir().join("bin")
    }

    /// `<home>/.oxide/bin/oxide-rtk.exe`, the rtk installer helper.
    #[must_use]
    pub fn oxide_rtk(&self) -> PathBuf {
        self.bin_dir().join(OXIDE_RTK)
    }

    /// `<home>/.oxide/bin/rtk.exe`, installed by `oxide-rtk install`.
    #[must_use]
    pub fn rtk_exe(&self) -> PathBuf {
        self.bin_dir().join(RTK)
    }

    /// `target/release/<name>` under a repository root, where `cargo build --release` writes.
    #[must_use]
    pub fn built_exe(root: &Path, name: &str) -> PathBuf {
        root.join("target").join("release").join(name)
    }

    /// `<home>/.oxide/logs`.
    #[must_use]
    pub fn logs_dir(&self) -> PathBuf {
        self.oxide_dir().join("logs")
    }

    /// `<lad>/Oxide/sill/<version>`.
    #[must_use]
    pub fn sill_version_dir(&self, version: &str) -> PathBuf {
        self.local_app_data.join("Oxide").join("sill").join(version)
    }

    /// `<lad>/Oxide/src/sill`, the default fork checkout.
    #[must_use]
    pub fn default_source_dir(&self) -> PathBuf {
        self.local_app_data.join("Oxide").join("src").join("sill")
    }

    /// `<lad>/Oxide/backups`.
    #[must_use]
    pub fn backups_dir(&self) -> PathBuf {
        self.local_app_data.join("Oxide").join("backups")
    }

    /// `<local-app-data>/Oxide/pins.json`, the pin snapshot used by uninstall.
    #[must_use]
    pub fn pins_file(&self) -> PathBuf {
        self.local_app_data.join("Oxide").join("pins.json")
    }

    /// Installed `bash.exe` under a Sill version directory and `shell_dir`.
    #[must_use]
    pub fn sill_bash(version_dir: &Path, shell_dir: &str) -> PathBuf {
        version_dir.join(shell_dir).join("bash.exe")
    }

    /// `<logs>/shell/sill/invocations.jsonl`, the `SILL_TRACE` target.
    #[must_use]
    pub fn trace_file(&self) -> PathBuf {
        self.logs_dir()
            .join("shell")
            .join("sill")
            .join("invocations.jsonl")
    }

    /// `<logs>/sessions`, the per-agent-session trace root (ADR 0003 extension).
    #[must_use]
    pub fn sessions_dir(&self) -> PathBuf {
        self.logs_dir().join("sessions")
    }

    /// Every log file of the ADR 0003 tree, created by the log-layout step.
    #[must_use]
    pub fn log_files(&self) -> Vec<PathBuf> {
        let logs = self.logs_dir();
        let mut files = Vec::new();
        for agent in ["claude", "codex"] {
            for name in ["tool-calls", "errors"] {
                files.push(
                    logs.join("agents")
                        .join(agent)
                        .join(format!("{name}.jsonl")),
                );
            }
        }
        for name in ["invocations", "processes", "execution", "errors"] {
            files.push(
                logs.join("shell")
                    .join("sill")
                    .join(format!("{name}.jsonl")),
            );
        }
        for name in ["installation", "configuration", "runtime"] {
            files.push(logs.join("oxide").join(format!("{name}.jsonl")));
        }
        files
    }

    /// `<logs>/oxide/installation.jsonl`.
    #[must_use]
    pub fn installation_log(&self) -> PathBuf {
        self.logs_dir().join("oxide").join("installation.jsonl")
    }
}
