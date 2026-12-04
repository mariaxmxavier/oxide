//! U2 and U3: remove the shims and the installed Sill version. Logs, `src/` and backups are kept.

use crate::application::steps::context::{Context, OXIDE_SHELL, satisfied_if, text};
use crate::domain::outcome::StepOutcome;
use crate::domain::plan::StepCheck;

/// Name of the Sill shim in `~/.oxide/bin`.
const SHIM: &str = "sill-bash.exe";

/// U2 check: neither shim is present.
pub fn shims_check(cx: &Context<'_>) -> StepCheck {
    let bin = cx.layout.bin_dir();
    let present = [SHIM, OXIDE_SHELL]
        .iter()
        .any(|name| cx.ports.fs.exists(&bin.join(name)));
    satisfied_if(!present, "shims are still installed")
}

/// U2: removes `sill-bash.exe` and `oxide-shell.exe`. The running `oxide.exe` cannot remove
/// itself, so its presence is reported as a warning.
pub fn shims(cx: &Context<'_>) -> Result<StepOutcome, String> {
    let fs = cx.ports.fs;
    let bin = cx.layout.bin_dir();
    for name in [SHIM, OXIDE_SHELL] {
        fs.remove_file(&bin.join(name)).map_err(text)?;
    }
    if fs.exists(&bin.join("oxide.exe")) {
        return Ok(StepOutcome::Warn(
            "remove ~/.oxide/bin after this process exits".to_owned(),
        ));
    }
    Ok(StepOutcome::Ok(format!("removed {SHIM} and {OXIDE_SHELL}")))
}

/// U3 check: the pinned Sill version directory is absent.
pub fn sill_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    let dir = cx.sill_version_dir()?;
    Ok(satisfied_if(
        !cx.ports.fs.exists(&dir),
        "Sill version directory is still installed",
    ))
}

/// U3: removes `<lad>/Oxide/sill/<version>`.
pub fn sill(cx: &Context<'_>) -> Result<StepOutcome, String> {
    let dir = cx
        .sill_version_dir()
        .map_err(|reason| format!("{reason}; run oxide uninstall from the repository checkout"))?;
    cx.ports.fs.remove_dir_all(&dir).map_err(text)?;
    Ok(StepOutcome::Ok(format!("removed {}", dir.display())))
}
