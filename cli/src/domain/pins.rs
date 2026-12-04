//! Pinned versions read from `dependencies/sill` and `dependencies/codex`.

/// Sill pin from `dependencies/sill/dependency.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SillPin {
    /// Release version, for example `0.6.4`; names the install directory.
    pub version: String,
    /// Fork repository URL.
    pub fork_url: String,
    /// Fork branch, for example `oxide/main`.
    pub fork_branch: String,
    /// Fork commit to check out; may be a `TBD-*` placeholder until pinned.
    pub fork_commit: String,
    /// Release zip URL.
    pub release_url: String,
    /// Expected lowercase SHA-256 of the release zip.
    pub release_sha256: String,
    /// Zip file name inside the version directory.
    pub asset: String,
    /// Directory inside the extracted zip that holds `bash.exe`.
    pub shell_dir: String,
}

/// Codex pin from `dependencies/codex/dependency.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexPin {
    /// Version policy (`latest`: Oxide always uses the newest Codex release).
    pub policy: String,
    /// Release tag the Oxide `[windows] shell_path` patch is built on.
    pub patch_base: String,
}

/// All pins read in one run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pins {
    /// Sill pin.
    pub sill: SillPin,
    /// Codex pin.
    pub codex: CodexPin,
}

/// Overlay marker written after step 6; proves which fork binary is installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayRecord {
    /// SHA-256 of the fork `bash.exe` that was copied.
    pub fork_bash: String,
    /// SHA-256 of `bash.exe` after the copy.
    pub installed_bash: String,
    /// SHA-256 of `sh.exe` after the copy.
    pub installed_sh: String,
}
