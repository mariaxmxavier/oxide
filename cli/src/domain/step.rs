//! Ordered install and uninstall steps and their identifiers.

/// One step of `oxide install`, `oxide uninstall` or `oxide status`.
///
/// Install steps appear in [`StepId::INSTALL_ORDER`]; uninstall steps in
/// [`StepId::UNINSTALL_ORDER`]. Ordering lives only in those constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepId {
    /// Runs `dotfiles install` (with `--force` when requested) before any Oxide step.
    Dotfiles,
    /// Reads `dependencies/sill` and `dependencies/codex`.
    Manifests,
    /// Downloads the Sill release zip and verifies its SHA-256.
    SillDownload,
    /// Extracts the Sill zip with `tar.exe`.
    SillExtract,
    /// Obtains the Sill fork source at the pinned commit.
    SillSource,
    /// Builds the fork with `cargo build --release --locked`.
    SillBuild,
    /// Overlays the fork `bash.exe` as `bash.exe` and `sh.exe`.
    SillOverlay,
    /// Builds `oxide-shell.exe` and `oxide-rtk.exe`, copies them and `oxide.exe` into `~/.oxide/bin`.
    OxideBinaries,
    /// Creates `sill-bash.exe` in `~/.oxide/bin`.
    ShimLinks,
    /// Creates the `~/.oxide/logs` layout (ADR 0003).
    LogLayout,
    /// Validates the shell for Claude Code with `oxide-shell configure claude`.
    ConfigureClaude,
    /// Sets user environment variables and prepends `~/.oxide/bin` to PATH.
    UserEnv,
    /// Writes the Codex `[windows] shell_path` with `oxide-shell configure codex`.
    ConfigureCodex,
    /// Registers the Claude `PreToolUse` hook with `oxide-shell configure claude`.
    ClaudeHook,
    /// Installs rtk with `oxide-rtk install` (`rtk.exe` and its agent hooks).
    Rtk,
    /// Runs `oxide-shell verify`.
    Verify,
    /// Restores rtk's agent hooks, then removes `rtk.exe` and `oxide-rtk.exe`.
    UninstallRtk,
    /// Restores user environment variables and removes the `~/.oxide/bin` PATH entry.
    UninstallEnv,
    /// Removes `sill-bash.exe` and `oxide-shell.exe` from `~/.oxide/bin`.
    UninstallShims,
    /// Removes the installed Sill version directory.
    UninstallSill,
}

impl StepId {
    /// Install steps in execution order.
    pub const INSTALL_ORDER: [StepId; 16] = [
        StepId::Dotfiles,
        StepId::Manifests,
        StepId::SillDownload,
        StepId::SillExtract,
        StepId::SillSource,
        StepId::SillBuild,
        StepId::SillOverlay,
        StepId::OxideBinaries,
        StepId::ShimLinks,
        StepId::LogLayout,
        StepId::ConfigureClaude,
        StepId::UserEnv,
        StepId::ConfigureCodex,
        StepId::ClaudeHook,
        StepId::Rtk,
        StepId::Verify,
    ];

    /// Uninstall steps in execution order.
    pub const UNINSTALL_ORDER: [StepId; 4] = [
        StepId::UninstallRtk,
        StepId::UninstallEnv,
        StepId::UninstallShims,
        StepId::UninstallSill,
    ];

    /// Stable identifier used in JSONL records, for example `sill-download`.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            StepId::Dotfiles => "dotfiles",
            StepId::Manifests => "manifests",
            StepId::SillDownload => "sill-download",
            StepId::SillExtract => "sill-extract",
            StepId::SillSource => "sill-source",
            StepId::SillBuild => "sill-build",
            StepId::SillOverlay => "sill-overlay",
            StepId::OxideBinaries => "oxide-binaries",
            StepId::ShimLinks => "shim-links",
            StepId::LogLayout => "log-layout",
            StepId::ConfigureClaude => "configure-claude",
            StepId::UserEnv => "user-env",
            StepId::ConfigureCodex => "configure-codex",
            StepId::ClaudeHook => "claude-hook",
            StepId::Rtk => "rtk",
            StepId::Verify => "verify",
            StepId::UninstallEnv => "uninstall-env",
            StepId::UninstallShims => "uninstall-shims",
            StepId::UninstallSill => "uninstall-sill",
            StepId::UninstallRtk => "uninstall-rtk",
        }
    }

    /// Human-readable name printed on the step line.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            StepId::Dotfiles => "dotfiles install",
            StepId::Manifests => "read manifests",
            StepId::SillDownload => "download Sill",
            StepId::SillExtract => "extract Sill",
            StepId::SillSource => "Sill source",
            StepId::SillBuild => "build Sill",
            StepId::SillOverlay => "overlay fork bash",
            StepId::OxideBinaries => "install oxide binaries",
            StepId::ShimLinks => "create shims",
            StepId::LogLayout => "create log layout",
            StepId::ConfigureClaude => "validate Claude shell",
            StepId::UserEnv => "set user environment",
            StepId::ConfigureCodex => "configure Codex",
            StepId::ClaudeHook => "register Claude hook",
            StepId::Rtk => "install rtk",
            StepId::Verify => "verify shell",
            StepId::UninstallEnv => "restore user environment",
            StepId::UninstallShims => "remove shims",
            StepId::UninstallSill => "remove Sill",
            StepId::UninstallRtk => "remove rtk",
        }
    }
}

/// Position of a step within its run, used for the `[n/N]` prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepLabel {
    /// One-based position of the step.
    pub number: usize,
    /// Total number of steps in the run.
    pub total: usize,
    /// The step being reported.
    pub id: StepId,
}
