//! Ordered install, uninstall and status steps and their identifiers.

/// One step of `oxide install`, `oxide uninstall` or `oxide status`.
///
/// Install steps appear in [`StepId::INSTALL_ORDER`]; uninstall steps in
/// [`StepId::UNINSTALL_ORDER`]. Ordering lives only in those constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepId {
    /// Rolls back a transaction journal left behind by an interrupted run.
    Recover,
    /// Creates the `~/.oxide/logs` layout (ADR 0003). Never truncates a log.
    LogLayout,
    /// Builds the locked runtime, stages it as an immutable release and verifies it.
    StageRuntime,
    /// Writes the install record that names the candidate release as active.
    RecordInstall,
    /// Publishes the release's `oxide-shell.exe` to the stable hook path `~/.oxide/bin`.
    PublishHelper,
    /// Publishes the release's `oxide-codex.exe` as the PATH shim `~/.oxide/bin/codex.exe`.
    PublishCodexShim,
    /// Validates and writes Claude Code settings with `oxide-shell configure claude`.
    ConfigureClaude,
    /// Always skipped: Codex uses the PATH shim and the `oxide-bash` MCP server, not
    /// `[windows] shell_path`.
    ConfigureCodex,
    /// Installs the release pinned in `dependencies/rtk/dependency.toml`.
    Rtk,
    /// Activates the runtime and the pinned RTK path in the user environment.
    UserEnv,
    /// Runs `oxide-shell doctor codex --fix --no-log`: PATH order and the `oxide-bash` MCP
    /// registration for stock Codex.
    ConfigureCodexBash,
    /// Runs `rtk init -g` for Claude Code and Codex, enables RTK telemetry and removes RTK's
    /// own Claude hook so that `oxide-shell` is the single Bash rewrite point.
    RtkSetup,
    /// Runs `oxide-shell verify` against the active shell.
    Verify,
    /// Deletes the transaction journal once every activation step has succeeded.
    Commit,
    /// Removes superseded Oxide-owned legacy assets and registrations.
    RetireLegacy,
    /// Restores the environment values Oxide owns.
    UninstallEnv,
    /// Removes Oxide-owned shell selection and hook registrations from agent settings.
    UninstallAgents,
    /// Runs `rtk init -g --uninstall` for Claude Code and Codex.
    UninstallRtkSetup,
    /// Removes only releases installed under `%LOCALAPPDATA%/Oxide/rtk`.
    UninstallRtk,
    /// Removes the active release files, the hook helper and the install record.
    UninstallRelease,
}

impl StepId {
    /// Install steps in execution order.
    pub const INSTALL_ORDER: [StepId; 15] = [
        StepId::Recover,
        StepId::LogLayout,
        StepId::StageRuntime,
        StepId::RecordInstall,
        StepId::PublishHelper,
        StepId::PublishCodexShim,
        StepId::ConfigureClaude,
        StepId::ConfigureCodex,
        StepId::Rtk,
        StepId::UserEnv,
        StepId::ConfigureCodexBash,
        StepId::RtkSetup,
        StepId::Verify,
        StepId::Commit,
        StepId::RetireLegacy,
    ];

    /// Uninstall steps in execution order.
    pub const UNINSTALL_ORDER: [StepId; 7] = [
        StepId::Recover,
        StepId::UninstallRtkSetup,
        StepId::UninstallRtk,
        StepId::UninstallEnv,
        StepId::UninstallAgents,
        StepId::UninstallRelease,
        StepId::RetireLegacy,
    ];

    /// Stable identifier used in JSONL records.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            StepId::Recover => "recover",
            StepId::LogLayout => "log-layout",
            StepId::StageRuntime => "stage-runtime",
            StepId::RecordInstall => "record-install",
            StepId::PublishHelper => "publish-helper",
            StepId::PublishCodexShim => "publish-codex-shim",
            StepId::ConfigureClaude => "configure-claude",
            StepId::ConfigureCodex => "configure-codex",
            StepId::Rtk => "rtk",
            StepId::UserEnv => "user-env",
            StepId::ConfigureCodexBash => "configure-codex-bash",
            StepId::RtkSetup => "rtk-setup",
            StepId::Verify => "verify",
            StepId::Commit => "commit",
            StepId::RetireLegacy => "retire-legacy",
            StepId::UninstallEnv => "uninstall-env",
            StepId::UninstallAgents => "uninstall-agents",
            StepId::UninstallRtkSetup => "uninstall-rtk-setup",
            StepId::UninstallRtk => "uninstall-rtk",
            StepId::UninstallRelease => "uninstall-release",
        }
    }

    /// Human-readable name printed on the step line.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            StepId::Recover => "recover interrupted install",
            StepId::LogLayout => "create log layout",
            StepId::StageRuntime => "stage and verify runtime",
            StepId::RecordInstall => "record active runtime",
            StepId::PublishHelper => "publish oxide-shell hook",
            StepId::PublishCodexShim => "publish oxide-codex shim",
            StepId::ConfigureClaude => "configure Claude shell",
            StepId::ConfigureCodex => "configure Codex shell",
            StepId::Rtk => "install pinned RTK",
            StepId::UserEnv => "activate user environment",
            StepId::ConfigureCodexBash => "configure Codex bash",
            StepId::RtkSetup => "configure global RTK",
            StepId::Verify => "verify shell",
            StepId::Commit => "commit install",
            StepId::RetireLegacy => "retire legacy assets",
            StepId::UninstallEnv => "restore user environment",
            StepId::UninstallAgents => "remove agent registrations",
            StepId::UninstallRtkSetup => "remove global RTK setup",
            StepId::UninstallRtk => "remove pinned RTK",
            StepId::UninstallRelease => "remove runtime release",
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
