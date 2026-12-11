//! Install, uninstall and status steps. Each step has a read-only `check` and an `apply`.
//!
//! [`check`] and [`apply`] dispatch on [`StepId`]. Fallible step bodies return
//! `Result<_, String>`; an `Err` becomes [`StepOutcome::Failed`] or a `Missing` reason.

pub mod agents;
pub mod context;
pub mod dotfiles;
pub mod env;
pub mod oxide;
pub mod rtk;
pub mod sill;
pub mod uninstall;

use crate::domain::outcome::StepOutcome;
use crate::domain::plan::StepCheck;
use crate::domain::step::StepId;

pub use context::Context;

/// True for steps that run on every install even when their check is satisfied. `dotfiles
/// install` is idempotent, so install always reapplies it; `oxide status` still reports it.
/// `Dotfiles` runs first and re-copies `~/.claude/settings.json` and `~/.codex/hooks.json` from
/// the harness image, which drops the rtk hooks, so `Rtk` must reapply them after it on every
/// install (its check only looks at rtk.exe and its version, which stay satisfied).
#[must_use]
pub const fn always_applies(id: StepId) -> bool {
    matches!(id, StepId::Dotfiles | StepId::Rtk)
}

/// Read-only check for one step. Never changes files, env or the registry.
#[must_use]
pub fn check(cx: &Context<'_>, id: StepId) -> StepCheck {
    let result = match id {
        StepId::Dotfiles => Ok(dotfiles::check()),
        StepId::Manifests => Ok(match cx.pins() {
            Ok(_) => StepCheck::Satisfied,
            Err(reason) => StepCheck::Missing(reason),
        }),
        StepId::SillDownload => sill::download_check(cx),
        StepId::SillExtract => sill::extract_check(cx),
        StepId::SillSource => sill::source_check(cx),
        StepId::SillBuild => sill::build_check(cx),
        StepId::SillOverlay => sill::overlay_check(cx),
        StepId::OxideBinaries => Ok(oxide::binaries_check(cx)),
        StepId::ShimLinks => oxide::shims_check(cx),
        StepId::LogLayout => Ok(oxide::logs_check(cx)),
        StepId::ConfigureClaude => Ok(agents::check_claude(cx)),
        StepId::ConfigureCodex => Ok(agents::check_codex(cx)),
        StepId::ClaudeHook => Ok(agents::check_claude_hook(cx)),
        StepId::Rtk => Ok(rtk::check(cx)),
        StepId::Verify => Ok(agents::check_verify(cx)),
        StepId::UserEnv => env::user_env_check(cx),
        StepId::UninstallRtk => Ok(uninstall::rtk_check(cx)),
        StepId::UninstallEnv => env::uninstall_env_check(cx),
        StepId::UninstallShims => Ok(uninstall::shims_check(cx)),
        StepId::UninstallSill => uninstall::sill_check(cx),
    };
    result.unwrap_or_else(StepCheck::Missing)
}

/// Applies one step. `on_line` receives each child output line (verbose output).
#[must_use]
pub fn apply(cx: &Context<'_>, id: StepId, on_line: &mut dyn FnMut(&str)) -> StepOutcome {
    let result = match id {
        StepId::Dotfiles => dotfiles::apply(cx, on_line),
        StepId::Manifests => manifests(cx),
        StepId::SillDownload => sill::download(cx, on_line),
        StepId::SillExtract => sill::extract(cx, on_line),
        StepId::SillSource => sill::source(cx, on_line),
        StepId::SillBuild => sill::build(cx, on_line),
        StepId::SillOverlay => sill::overlay(cx),
        StepId::OxideBinaries => oxide::binaries(cx, on_line),
        StepId::ShimLinks => oxide::shims(cx),
        StepId::LogLayout => oxide::logs(cx),
        StepId::ConfigureClaude => agents::configure_claude(cx, on_line),
        StepId::UserEnv => env::user_env(cx),
        StepId::ConfigureCodex => agents::configure_codex(cx, on_line),
        StepId::ClaudeHook => agents::configure_claude_hook(cx, on_line),
        StepId::Rtk => rtk::apply(cx, on_line),
        StepId::Verify => agents::verify(cx, on_line),
        StepId::UninstallRtk => uninstall::rtk(cx, on_line),
        StepId::UninstallEnv => env::uninstall_env(cx),
        StepId::UninstallShims => uninstall::shims(cx),
        StepId::UninstallSill => uninstall::sill(cx),
    };
    result.unwrap_or_else(StepOutcome::Failed)
}

/// Step 2: loads and validates the pins (the adapter rejects unsupported lines).
fn manifests(cx: &Context<'_>) -> Result<StepOutcome, String> {
    let pins = cx.pins()?;
    Ok(StepOutcome::Ok(format!(
        "sill {}, codex policy {} (patch base {})",
        pins.sill.version, pins.codex.policy, pins.codex.patch_base
    )))
}
