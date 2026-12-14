//! Install layout: every path under `<home>/.oxide` and `<local-app-data>/Oxide`.

use std::path::{Path, PathBuf};

/// Name of the Oxide shell helper, both in a release and in the stable hook directory.
pub const OXIDE_SHELL: &str = "oxide-shell.exe";

/// Resolved base directories for one run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// Base for `.oxide` (`--home` or `%USERPROFILE%`).
    pub home: PathBuf,
    /// Base for `Oxide` (`--local-app-data` or `%LOCALAPPDATA%`).
    pub local_app_data: PathBuf,
}

impl Layout {
    /// `<home>/.oxide`. Every path Oxide owns lives beneath it, except the backups.
    #[must_use]
    pub fn oxide_dir(&self) -> PathBuf {
        self.home.join(".oxide")
    }

    /// `<home>/.oxide/bin`: the stable directory that holds the hook helper.
    #[must_use]
    pub fn bin_dir(&self) -> PathBuf {
        self.oxide_dir().join("bin")
    }

    /// `<home>/.oxide/bin/oxide-shell.exe`, the path named by the Claude `PreToolUse` hook.
    #[must_use]
    pub fn hook_helper(&self) -> PathBuf {
        self.bin_dir().join(OXIDE_SHELL)
    }

    /// `<home>/.oxide/oxide`: the stable, Oxide-named directory agents are configured with. It holds
    /// copies of the active release's launchers and engine, so the configured path survives a
    /// reinstall that replaces and deletes the versioned release directory. Claude Code accepts
    /// only a file named `bash.exe` or `sh.exe`, so the Oxide name lives in the directory.
    #[must_use]
    pub fn stable_shell_dir(&self) -> PathBuf {
        self.oxide_dir().join("oxide")
    }

    /// `<home>/.oxide/oxide/bash.exe`, the path written to `CLAUDE_CODE_GIT_BASH_PATH`.
    #[must_use]
    pub fn stable_bash(&self) -> PathBuf {
        self.stable_shell_dir().join("bash.exe")
    }

    /// `<home>/.oxide/bin/codex.exe`: the PATH shim that starts stock Codex with Oxide shell.
    #[must_use]
    pub fn codex_shim(&self) -> PathBuf {
        self.bin_dir().join("codex.exe")
    }

    /// `<home>/.oxide/releases`: immutable runtime releases, one directory per release id.
    #[must_use]
    pub fn releases_dir(&self) -> PathBuf {
        self.oxide_dir().join("releases")
    }

    /// `<home>/.oxide/releases/<id>`.
    #[must_use]
    pub fn release_dir(&self, id: &str) -> PathBuf {
        self.releases_dir().join(id)
    }

    /// `<home>/.oxide/install.json`: the record of the active release and prior environment.
    #[must_use]
    pub fn install_record(&self) -> PathBuf {
        self.oxide_dir().join("install.json")
    }

    /// `<home>/.oxide/install-transaction.json`: the journal of an in-flight install.
    #[must_use]
    pub fn journal(&self) -> PathBuf {
        self.oxide_dir().join("install-transaction.json")
    }

    /// `<home>/.oxide/pending-releases.json`: releases kept back from removal because something
    /// still named them. Removed by the next commit or uninstall once nothing names them.
    #[must_use]
    pub fn pending_releases(&self) -> PathBuf {
        self.oxide_dir().join("pending-releases.json")
    }

    /// `<local-app-data>/Oxide/rtk`, the private root for Oxide's pinned RTK releases.
    #[must_use]
    pub fn rtk_root(&self) -> PathBuf {
        self.local_app_data.join("Oxide").join("rtk")
    }

    /// `<local-app-data>/Oxide/rtk/<version>`.
    #[must_use]
    pub fn rtk_release_dir(&self, version: &str) -> PathBuf {
        self.rtk_root().join(version)
    }

    /// The pinned executable, separate from a user's `~/.oxide/bin/rtk.exe`.
    #[must_use]
    pub fn rtk_exe(&self, version: &str) -> PathBuf {
        self.rtk_release_dir(version).join("rtk.exe")
    }

    /// `<home>/.oxide/install.lock`: the lock that serialises mutating operations.
    #[must_use]
    pub fn lock_file(&self) -> PathBuf {
        self.oxide_dir().join("install.lock")
    }

    /// `<home>/.oxide/logs`.
    #[must_use]
    pub fn logs_dir(&self) -> PathBuf {
        self.oxide_dir().join("logs")
    }

    /// `<lad>/Oxide/backups`: timestamped copies of files replaced by an install.
    #[must_use]
    pub fn backups_dir(&self) -> PathBuf {
        self.local_app_data.join("Oxide").join("backups")
    }

    /// `<lad>/Oxide`: the legacy Sill tree and source checkout were created under it.
    #[must_use]
    pub fn legacy_root(&self) -> PathBuf {
        self.local_app_data.join("Oxide")
    }

    /// `<logs>/shell/oxide/invocations.jsonl`, the `OXIDE_TRACE_PATH` target.
    #[must_use]
    pub fn trace_file(&self) -> PathBuf {
        self.logs_dir()
            .join("shell")
            .join("oxide")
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
                    .join("oxide")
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

    /// The Sill trees earlier releases created under `<lad>/Oxide`.
    #[must_use]
    pub fn legacy_trees(&self) -> [PathBuf; 2] {
        let root = self.legacy_root();
        [root.join("sill"), root.join("src").join("sill")]
    }

    /// True when `text` (a path, or a PATH entry) names something Oxide owns: under
    /// `<home>/.oxide` or under a legacy Sill tree. A value naming a legacy tree must never be
    /// saved as the user's prior value, because migration deletes the tree.
    ///
    /// Comparison ignores case, slash direction and trailing separators, because Windows
    /// accepts all of them for the same location.
    #[must_use]
    pub fn owns(&self, text: &str) -> bool {
        is_within(text, &self.oxide_dir())
            || is_within(text, &self.rtk_root())
            || self.legacy_trees().iter().any(|tree| is_within(text, tree))
    }
}

/// True when `text` names `root` or something below it, ignoring case, slash direction and
/// trailing separators.
#[must_use]
pub fn is_within(text: &str, root: &Path) -> bool {
    let root = normalize(&root.display().to_string());
    let candidate = normalize(text);
    candidate == root || candidate.starts_with(&format!("{root}\\"))
}

/// Lowercase, backslash-separated form without trailing separators.
fn normalize(text: &str) -> String {
    text.trim()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::Layout;

    fn layout() -> Layout {
        Layout {
            home: PathBuf::from(r"C:\Users\tester"),
            local_app_data: PathBuf::from(r"C:\Users\tester\AppData\Local"),
        }
    }

    #[test]
    fn owns_paths_below_the_oxide_directory_only() {
        let layout = layout();
        assert!(layout.owns(r"C:\Users\tester\.oxide\releases\oxide-1\bin\bash.exe"));
        assert!(layout.owns(r"c:/users/TESTER/.oxide/bin/"));
        assert!(layout.owns(r"C:\Users\tester\AppData\Local\Oxide\rtk\1.3.0\rtk.exe"));
        assert!(!layout.owns(r"C:\Users\tester\.oxide-other\bin"));
        assert!(!layout.owns(r"C:\Program Files\Git\bin\bash.exe"));
        assert!(!layout.owns(""));
        assert!(layout.owns(r"C:\Users\tester\AppData\Local\Oxide\sill\0.6.4\sill\bash.exe"));
        assert!(!layout.owns(r"C:\Users\tester\AppData\Local\Oxide\backups"));
    }
}
