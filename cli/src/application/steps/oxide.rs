//! Steps 7-9: the Oxide binaries, the `sill-bash.exe` shim and the log layout.

use std::path::PathBuf;

use crate::application::steps::context::{
    Context, OXIDE_SHELL, command, is_locked, satisfied_if, text,
};
use crate::domain::outcome::StepOutcome;
use crate::domain::plan::StepCheck;

/// Name of the Sill shim in `~/.oxide/bin`.
const SHIM: &str = "sill-bash.exe";

/// Step 7 check: `~/.oxide/bin` holds the current `oxide-shell.exe` and `oxide.exe`.
pub fn binaries_check(cx: &Context<'_>) -> StepCheck {
    let root = match cx.repo_root() {
        Ok(root) => root.to_path_buf(),
        Err(reason) => return StepCheck::Missing(reason),
    };
    let built = built_shell(&root);
    let bin = cx.layout.bin_dir();
    if !cx.ports.fs.exists(&built) {
        return StepCheck::Missing("oxide-shell.exe is not built".to_owned());
    }
    if !cx.same_file(&built, &bin.join(OXIDE_SHELL)) {
        return StepCheck::Missing("installed oxide-shell.exe differs from the build".to_owned());
    }
    match &cx.ports.running_exe {
        Some(running) => satisfied_if(
            cx.same_file(running, &bin.join("oxide.exe")),
            "installed oxide.exe differs from the running binary",
        ),
        None => StepCheck::Satisfied,
    }
}

/// Step 7: builds `oxide-shell` from the repository root, copies it and the running
/// `oxide.exe` into `~/.oxide/bin`. A locked target is a warning, not a failure.
pub fn binaries(cx: &Context<'_>, on_line: &mut dyn FnMut(&str)) -> Result<StepOutcome, String> {
    let root = cx.repo_root().map_err(|reason| {
        format!("{reason}; oxide-shell is built from the repository root, run oxide install from the checkout")
    })?;
    let root = root.to_path_buf();
    let spec = command(
        "cargo",
        ["build", "--release", "--locked", "-p", "oxide-shell"]
            .iter()
            .map(|arg| (*arg).to_owned())
            .collect(),
        Some(root.clone()),
    );
    let (code, lines) = cx.run(&spec, on_line)?;
    if code != 0 {
        if lines.iter().any(|line| is_locked(line)) {
            return Ok(StepOutcome::Warn(
                "oxide-shell.exe is in use; close it and rerun oxide install".to_owned(),
            ));
        }
        return Err(format!("cargo build exited with code {code}"));
    }

    let fs = cx.ports.fs;
    let bin = cx.layout.bin_dir();
    fs.create_dir_all(&bin).map_err(text)?;
    let shell_target = bin.join(OXIDE_SHELL);
    if let Err(error) = fs.copy(&built_shell(&root), &shell_target) {
        let message = error.to_string();
        if is_locked(&message) {
            return Ok(StepOutcome::Warn(format!(
                "{} is in use; close it and rerun oxide install",
                shell_target.display()
            )));
        }
        return Err(message);
    }

    let mut installed = vec![OXIDE_SHELL.to_owned()];
    if let Some(running) = &cx.ports.running_exe {
        let target = bin.join("oxide.exe");
        if !cx.same_file(running, &target) {
            if let Err(error) = fs.copy(running, &target) {
                return Ok(StepOutcome::Warn(format!(
                    "cannot replace {}: {error}",
                    target.display()
                )));
            }
            installed.push("oxide.exe".to_owned());
        }
    }
    Ok(StepOutcome::Ok(format!(
        "installed {}",
        installed.join(", ")
    )))
}

/// `target/release/oxide-shell.exe` under the repository root.
fn built_shell(root: &std::path::Path) -> PathBuf {
    root.join("target").join("release").join(OXIDE_SHELL)
}

/// Step 8 check: `sill-bash.exe` is a link to, or an identical copy of, the Sill `bash.exe`.
pub fn shims_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    let target = cx.installed_bash()?;
    let shim = cx.layout.bin_dir().join(SHIM);
    let fs = cx.ports.fs;
    if fs.read_link(&shim).is_some_and(|link| link == target) {
        return Ok(StepCheck::Satisfied);
    }
    let is_copy = fs.read_link(&shim).is_none()
        && fs.file_len(&shim).is_some()
        && fs.file_len(&shim) == fs.file_len(&target)
        && cx.same_file(&shim, &target);
    Ok(satisfied_if(is_copy, "sill-bash.exe is missing or stale"))
}

/// Step 8: replaces the shim with a symlink. Without symlink privilege it falls back to a
/// hard link, then to a copy. Anything but a symlink is reported as a warning.
pub fn shims(cx: &Context<'_>) -> Result<StepOutcome, String> {
    let target = cx.installed_bash()?;
    let shim = cx.layout.bin_dir().join(SHIM);
    let fs = cx.ports.fs;
    if !fs.exists(&target) {
        return Err(format!(
            "{} is missing; sill-extract must run first",
            target.display()
        ));
    }
    fs.create_dir_all(&cx.layout.bin_dir()).map_err(text)?;
    fs.remove_file(&shim).map_err(text)?;

    match fs.symlink_file(&target, &shim) {
        Ok(()) => Ok(StepOutcome::Ok(format!(
            "symlink {SHIM} to the Sill bash.exe"
        ))),
        Err(error) => {
            let privilege = matches!(
                error,
                crate::application::ports::filesystem::FsError::LinkPrivilege { .. }
            );
            if privilege && fs.hard_link(&target, &shim).is_ok() {
                return Ok(StepOutcome::Warn(format!(
                    "{SHIM} is a hard link, not a symlink; enable Developer Mode for symlinks"
                )));
            }
            fs.copy(&target, &shim).map_err(text)?;
            Ok(StepOutcome::Warn(format!(
                "{SHIM} is a copy, not a symlink ({error})"
            )))
        }
    }
}

/// Step 9 check: the logs directory and every ADR 0003 log file exist.
pub fn logs_check(cx: &Context<'_>) -> StepCheck {
    let fs = cx.ports.fs;
    let complete = fs.is_dir(&cx.layout.logs_dir())
        && fs.is_dir(&cx.layout.sessions_dir())
        && cx.layout.log_files().iter().all(|file| fs.exists(file));
    satisfied_if(complete, "log layout is incomplete")
}

/// Step 9: creates the ADR 0003 directories and empty files. Never truncates.
pub fn logs(cx: &Context<'_>) -> Result<StepOutcome, String> {
    let fs = cx.ports.fs;
    fs.create_dir_all(&cx.layout.logs_dir()).map_err(text)?;
    fs.create_dir_all(&cx.layout.sessions_dir()).map_err(text)?;
    let files = cx.layout.log_files();
    for file in &files {
        if let Some(parent) = file.parent() {
            fs.create_dir_all(parent).map_err(text)?;
        }
        fs.create_empty_file(file).map_err(text)?;
    }
    Ok(StepOutcome::Ok(format!("{} log files ready", files.len())))
}
