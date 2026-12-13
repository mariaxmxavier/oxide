//! Install, uninstall and status steps. Each step has a read-only `check` and an `apply`.
//!
//! [`check`] and [`apply`] dispatch on [`StepId`]. Fallible step bodies return
//! `Result<_, String>`; an `Err` becomes [`StepOutcome::Failed`] or a `Missing` reason.
//! Install steps that change the machine run inside the transaction journal (see
//! [`transaction`]), so a failure at any point can be rolled back.

pub mod agents;
pub mod codex_bash;
pub mod context;
pub mod env;
pub mod legacy;
pub mod oxide;
pub mod payload;
pub mod pending;
pub mod record;
pub mod rtk;
pub mod rtk_setup;
pub mod transaction;

use crate::domain::outcome::StepOutcome;
use crate::domain::plan::StepCheck;
use crate::domain::step::StepId;

use agents::Agent;
use transaction::Transaction;

pub use context::Context;

/// True for steps that run on every install even when their check is satisfied. The runtime
/// is always rebuilt and re-verified, and the release identity makes an unchanged build a
/// no-op. Commit always runs so that the journal of a run is never left behind. The Codex
/// doctor always runs so that its line is printed; an unchanged result is a skipped outcome.
#[must_use]
pub const fn always_applies(id: StepId) -> bool {
    matches!(
        id,
        StepId::StageRuntime | StepId::Commit | StepId::ConfigureCodexBash
    )
}

/// Read-only check for one step. Never changes files, the environment or the registry.
#[must_use]
pub fn check(cx: &Context<'_>, id: StepId) -> StepCheck {
    let result = match id {
        StepId::Recover => oxide::recover_check(cx),
        StepId::LogLayout => Ok(oxide::logs_check(cx)),
        StepId::StageRuntime => oxide::stage_check(cx),
        StepId::RecordInstall => oxide::record_check(cx),
        StepId::PublishHelper => oxide::helper_check(cx),
        StepId::PublishCodexShim => oxide::shim_check(cx),
        StepId::Rtk => rtk::check(cx),
        StepId::ConfigureClaude => agents::check(cx, Agent::Claude),
        StepId::ConfigureCodex => agents::check(cx, Agent::Codex),
        StepId::UserEnv => env::check_active(cx),
        StepId::ConfigureCodexBash => codex_bash::check(cx),
        StepId::RtkSetup => rtk_setup::check(cx),
        StepId::Verify => agents::verify_check(cx),
        StepId::Commit => oxide::commit_check(cx),
        StepId::RetireLegacy => legacy::check(cx),
        StepId::UninstallEnv => env::check_uninstall(cx),
        StepId::UninstallAgents => agents::uninstall_check(cx),
        StepId::UninstallRtkSetup => rtk_setup::uninstall_check(cx),
        StepId::UninstallRtk => rtk::uninstall_check(cx),
        StepId::UninstallRelease => oxide::release_uninstall_check(cx),
    };
    result.unwrap_or_else(StepCheck::Missing)
}

/// Applies one step.
#[must_use]
pub fn apply(cx: &Context<'_>, id: StepId) -> StepOutcome {
    let result = match id {
        StepId::Recover => oxide::recover(cx),
        StepId::LogLayout => oxide::logs(cx),
        StepId::StageRuntime => with_transaction(cx, |tx| oxide::stage(cx, tx)),
        StepId::RecordInstall => with_transaction(cx, |tx| oxide::record(cx, tx)),
        StepId::PublishHelper => with_transaction(cx, |tx| oxide::publish_helper(cx, tx)),
        StepId::PublishCodexShim => with_transaction(cx, |tx| oxide::publish_codex_shim(cx, tx)),
        StepId::Rtk => rtk::install(cx),
        StepId::ConfigureClaude => {
            with_transaction(cx, |tx| agents::configure(cx, tx, Agent::Claude))
        }
        StepId::ConfigureCodex => {
            with_transaction(cx, |tx| agents::configure(cx, tx, Agent::Codex))
        }
        StepId::UserEnv => with_transaction(cx, |tx| env::activate(cx, tx)),
        StepId::ConfigureCodexBash => codex_bash::apply(cx),
        StepId::RtkSetup => rtk_setup::apply(cx),
        StepId::Verify => with_transaction(cx, |tx| agents::verify(cx, tx)),
        StepId::Commit => oxide::commit(cx),
        StepId::RetireLegacy => legacy::retire(cx),
        StepId::UninstallEnv => env::uninstall(cx),
        StepId::UninstallAgents => agents::uninstall(cx),
        StepId::UninstallRtkSetup => rtk_setup::uninstall(cx),
        StepId::UninstallRtk => rtk::uninstall(cx, !cx.options.has_overrides()),
        StepId::UninstallRelease => oxide::release_uninstall(cx),
    };
    result.unwrap_or_else(StepOutcome::Failed)
}

/// Runs `step` with the install transaction open. The journal is created on first use and
/// persists until commit or rollback.
fn with_transaction<T>(
    cx: &Context<'_>,
    step: impl FnOnce(&mut Transaction<'_, '_>) -> Result<T, String>,
) -> Result<T, String> {
    let mut tx = Transaction::open(cx)?;
    step(&mut tx)
}
