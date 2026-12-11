//! U1, U3 and U4: remove rtk, the shims and the installed Sill version. Logs, `src/` and backups are kept.

use crate::application::steps::context::{Context, OXIDE_SHELL, command, satisfied_if, text};
use crate::domain::layout::OXIDE_RTK;
use crate::domain::outcome::StepOutcome;
use crate::domain::plan::StepCheck;

/// Name of the Sill shim in `~/.oxide/bin`.
const SHIM: &str = "sill-bash.exe";

/// U1 check: neither rtk binary is present.
pub fn rtk_check(cx: &Context<'_>) -> StepCheck {
    let fs = cx.ports.fs;
    let present = fs.exists(&cx.layout.rtk_exe()) || fs.exists(&cx.layout.oxide_rtk());
    satisfied_if(!present, "rtk is still installed")
}

/// U1: when `rtk.exe` exists and no `--home` or `--local-app-data` is given, runs
/// `rtk.exe init -g --uninstall` and `rtk.exe init -g --codex --uninstall`. A non-zero exit is a
/// warning, not a failure. Then removes `rtk.exe` and `oxide-rtk.exe` from `~/.oxide/bin`.
pub fn rtk(cx: &Context<'_>, on_line: &mut dyn FnMut(&str)) -> Result<StepOutcome, String> {
    let fs = cx.ports.fs;
    let rtk = cx.layout.rtk_exe();
    let mut warnings = Vec::new();
    if fs.exists(&rtk) && !cx.options.has_overrides() {
        let program = rtk.display().to_string();
        for args in [
            vec!["init", "-g", "--uninstall"],
            vec!["init", "-g", "--codex", "--uninstall"],
        ] {
            let spec = command(
                &program,
                args.iter().map(|arg| (*arg).to_owned()).collect(),
                None,
            );
            match cx.run(&spec, on_line) {
                Ok((0, _)) => {}
                Ok((code, _)) => {
                    warnings.push(format!("rtk {} exited with code {code}", args.join(" ")));
                }
                Err(reason) => warnings.push(reason),
            }
        }
    }
    for path in [rtk, cx.layout.oxide_rtk()] {
        fs.remove_file(&path).map_err(text)?;
    }
    if warnings.is_empty() {
        Ok(StepOutcome::Ok(format!("removed rtk.exe and {OXIDE_RTK}")))
    } else {
        Ok(StepOutcome::Warn(warnings.join("; ")))
    }
}

/// U3 check: neither shim is present.
pub fn shims_check(cx: &Context<'_>) -> StepCheck {
    let bin = cx.layout.bin_dir();
    let present = [SHIM, OXIDE_SHELL]
        .iter()
        .any(|name| cx.ports.fs.exists(&bin.join(name)));
    satisfied_if(!present, "shims are still installed")
}

/// U3: removes `sill-bash.exe` and `oxide-shell.exe`. The running `oxide.exe` cannot remove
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

/// U4 check: the pinned Sill version directory is absent.
pub fn sill_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    let dir = cx.sill_version_dir()?;
    Ok(satisfied_if(
        !cx.ports.fs.exists(&dir),
        "Sill version directory is still installed",
    ))
}

/// U4: removes `<lad>/Oxide/sill/<version>`.
pub fn sill(cx: &Context<'_>) -> Result<StepOutcome, String> {
    let dir = cx.sill_version_dir()?;
    cx.ports.fs.remove_dir_all(&dir).map_err(text)?;
    Ok(StepOutcome::Ok(format!("removed {}", dir.display())))
}
