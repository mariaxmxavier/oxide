//! Steps 2-6: download, extract, obtain source, build and overlay the Sill fork.

use std::path::{Path, PathBuf};

use crate::application::steps::context::{Context, command, git_spec, satisfied_if, text};
use crate::domain::outcome::StepOutcome;
use crate::domain::pins::OverlayRecord;
use crate::domain::plan::StepCheck;

/// Placeholder prefix of a fork commit that has not been pinned yet (decision D4).
const UNPINNED: &str = "TBD";

/// Path of the release zip inside the version directory.
fn zip_path(cx: &Context<'_>) -> Result<PathBuf, String> {
    cx.sill_asset_path()
}

/// `<file>.part`, the download target before the hash is verified.
fn part_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".part");
    PathBuf::from(name)
}

/// `<file>.orig`, the upstream copy kept before the overlay.
fn orig_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".orig");
    PathBuf::from(name)
}

/// Step 2 check: the zip exists and matches the pinned SHA-256.
pub fn download_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    let zip = zip_path(cx)?;
    if !cx.ports.fs.exists(&zip) {
        return Ok(StepCheck::Missing("archive not downloaded".to_owned()));
    }
    let expected = cx.pins()?.sill.release_sha256.clone();
    Ok(satisfied_if(
        cx.hash_eq(&zip, &expected),
        "archive does not match the pinned SHA-256",
    ))
}

/// Step 2: downloads to `.part`, verifies the SHA-256, then renames into place.
pub fn download(cx: &Context<'_>, on_line: &mut dyn FnMut(&str)) -> Result<StepOutcome, String> {
    let fs = cx.ports.fs;
    let pins = cx.pins()?;
    let zip = zip_path(cx)?;
    let part = part_path(&zip);
    fs.create_dir_all(&cx.sill_version_dir()?).map_err(text)?;
    fs.remove_file(&part).map_err(text)?;

    if let Err(error) = cx
        .ports
        .downloader
        .download(&pins.sill.release_url, &part, on_line)
    {
        let _ = fs.remove_file(&part);
        return Err(error.to_string());
    }
    let actual = match cx.sha256(&part) {
        Ok(hash) => hash,
        Err(error) => {
            let _ = fs.remove_file(&part);
            return Err(error);
        }
    };
    if !actual.eq_ignore_ascii_case(&pins.sill.release_sha256) {
        let _ = fs.remove_file(&part);
        return Err(format!(
            "sha256 mismatch: expected {}, got {actual}",
            pins.sill.release_sha256
        ));
    }
    fs.rename(&part, &zip).map_err(text)?;
    Ok(StepOutcome::Ok(format!(
        "verified sha256 of {}",
        pins.sill.asset
    )))
}

/// Step 3 check: the shell's `bash.exe` exists in the version directory.
pub fn extract_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    let bash = cx.installed_bash()?;
    Ok(satisfied_if(
        cx.ports.fs.exists(&bash),
        "bash.exe is not extracted",
    ))
}

/// Step 3: removes the shell directory and extracts the zip with `tar.exe`.
pub fn extract(cx: &Context<'_>, on_line: &mut dyn FnMut(&str)) -> Result<StepOutcome, String> {
    let zip = zip_path(cx)?;
    let version_dir = cx.sill_version_dir()?;
    cx.ports
        .fs
        .remove_dir_all(&cx.sill_shell_dir()?)
        .map_err(text)?;
    cx.ports
        .archive
        .extract(&zip, &version_dir, on_line)
        .map_err(text)?;
    let bash = cx.installed_bash()?;
    if !cx.ports.fs.exists(&bash) {
        return Err(format!("archive has no {}", bash.display()));
    }
    Ok(StepOutcome::Ok(format!(
        "extracted to {}",
        version_dir.display()
    )))
}

/// Step 4 check: the source is a git checkout whose HEAD is the pinned fork commit.
pub fn source_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    let pins = cx.pins()?;
    if pins.sill.fork_commit.starts_with(UNPINNED) {
        return Ok(StepCheck::Missing("fork commit not pinned".to_owned()));
    }
    let dir = cx.source_dir();
    if !cx.ports.fs.is_dir(&dir) {
        return Ok(StepCheck::Missing("source checkout not present".to_owned()));
    }
    match head(cx, &dir) {
        Ok(hash) if hash.eq_ignore_ascii_case(&pins.sill.fork_commit) => Ok(StepCheck::Satisfied),
        Ok(hash) => Ok(StepCheck::Missing(format!(
            "HEAD {hash} is not the pinned commit"
        ))),
        Err(reason) => Ok(StepCheck::Missing(reason)),
    }
}

/// Step 4: uses `--source` as is (never checked out), or clones and detaches at the pin.
pub fn source(cx: &Context<'_>, on_line: &mut dyn FnMut(&str)) -> Result<StepOutcome, String> {
    let pins = cx.pins()?;
    if pins.sill.fork_commit.starts_with(UNPINNED) {
        return Err(
            "fork commit not pinned; the orchestrator must pin it before a real run".to_owned(),
        );
    }
    let commit = pins.sill.fork_commit.clone();
    let dir = cx.source_dir();

    if cx.options.source.is_some() {
        let hash = head(cx, &dir)?;
        if hash.eq_ignore_ascii_case(&commit) {
            return Ok(StepOutcome::Ok(format!("source is at {commit}")));
        }
        return Err(format!(
            "HEAD {hash} differs from the pinned commit {commit}; --source is never checked out"
        ));
    }

    if cx.ports.fs.is_dir(&dir) {
        let args = vec![
            "cat-file".to_owned(),
            "-e".to_owned(),
            format!("{commit}^{{commit}}"),
        ];
        let (code, _) = cx.run(&git_spec(args, Some(dir.clone())), &mut |_| {})?;
        if code != 0 {
            let args = vec![
                "fetch".to_owned(),
                "--no-tags".to_owned(),
                pins.sill.fork_url.clone(),
                format!("refs/heads/{}", pins.sill.fork_branch),
            ];
            let (code, _) = cx.run(&git_spec(args, Some(dir.clone())), on_line)?;
            if code != 0 {
                return Err(format!(
                    "git fetch of the pinned Sill branch exited with code {code}"
                ));
            }
        }
    } else {
        if let Some(parent) = dir.parent() {
            cx.ports.fs.create_dir_all(parent).map_err(text)?;
        }
        let args = vec![
            "clone".to_owned(),
            "--branch".to_owned(),
            pins.sill.fork_branch.clone(),
            pins.sill.fork_url.clone(),
            dir.display().to_string(),
        ];
        let (code, _) = cx.run(&git_spec(args, None), on_line)?;
        if code != 0 {
            return Err(format!("git clone exited with code {code}"));
        }
    }

    let args = vec!["checkout".to_owned(), "--detach".to_owned(), commit.clone()];
    let (code, _) = cx.run(&git_spec(args, Some(dir)), on_line)?;
    if code != 0 {
        return Err(format!("git checkout exited with code {code}"));
    }
    Ok(StepOutcome::Ok(format!("checked out {commit}")))
}

/// HEAD commit of a git checkout, or the reason it is not one.
fn head(cx: &Context<'_>, dir: &Path) -> Result<String, String> {
    let spec = git_spec(
        vec!["rev-parse".to_owned(), "HEAD".to_owned()],
        Some(dir.to_path_buf()),
    );
    let (code, lines) = cx.run(&spec, &mut |_: &str| {})?;
    if code != 0 {
        return Err(format!("{} is not a git checkout", dir.display()));
    }
    lines
        .first()
        .map(|line| line.trim().to_owned())
        .ok_or_else(|| "git printed no HEAD".to_owned())
}

/// Step 5 check: the source is at the pin and the fork `bash.exe` is built.
pub fn build_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    if let StepCheck::Missing(reason) = source_check(cx)? {
        return Ok(StepCheck::Missing(reason));
    }
    if !cx.can_reuse_sill_build(&cx.pins()?.sill.fork_commit) {
        return Ok(StepCheck::Missing(
            "Sill build has no matching installed pin".to_owned(),
        ));
    }
    Ok(satisfied_if(
        cx.ports.fs.exists(&cx.fork_bash()),
        "fork bash.exe is not built",
    ))
}

/// Step 5: `cargo build --release --locked` in the source checkout.
pub fn build(cx: &Context<'_>, on_line: &mut dyn FnMut(&str)) -> Result<StepOutcome, String> {
    if let StepCheck::Missing(reason) = source_check(cx)? {
        return Err(reason);
    }
    let spec = command(
        "cargo",
        vec![
            "build".to_owned(),
            "--release".to_owned(),
            "--locked".to_owned(),
        ],
        Some(cx.source_dir()),
    );
    let (code, _) = cx.run(&spec, on_line)?;
    if code != 0 {
        return Err(format!("cargo build exited with code {code}"));
    }
    if !cx.ports.fs.exists(&cx.fork_bash()) {
        return Err("cargo build did not produce target/release/bash.exe".to_owned());
    }
    Ok(StepOutcome::Ok("built target/release/bash.exe".to_owned()))
}

/// Step 6 check: the overlay record exists and matches the fork and installed files.
pub fn overlay_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    let sill = cx.sill_shell_dir()?;
    let Some(record) = cx.ports.state.read_overlay(&sill) else {
        return Ok(StepCheck::Missing("no overlay record".to_owned()));
    };
    let fork = cx.fork_bash();
    if !cx.ports.fs.exists(&fork) {
        return Ok(StepCheck::Missing("fork bash.exe is not built".to_owned()));
    }
    if !cx.hash_eq(&fork, &record.fork_bash) {
        return Ok(StepCheck::Missing(
            "fork bash.exe differs from the overlay record".to_owned(),
        ));
    }
    if !cx.hash_eq(&sill.join("bash.exe"), &record.installed_bash) {
        return Ok(StepCheck::Missing(
            "installed bash.exe differs from the overlay record".to_owned(),
        ));
    }
    Ok(satisfied_if(
        cx.hash_eq(&sill.join("sh.exe"), &record.installed_sh),
        "installed sh.exe differs from the overlay record",
    ))
}

/// Step 6: keeps `*.orig` upstream copies once, copies the fork `bash.exe` over `bash.exe`
/// and `sh.exe`, then writes the overlay record.
pub fn overlay(cx: &Context<'_>) -> Result<StepOutcome, String> {
    let fs = cx.ports.fs;
    let fork = cx.fork_bash();
    if !fs.exists(&fork) {
        return Err("fork bash.exe is not built; sill-build must run first".to_owned());
    }
    let sill = cx.sill_shell_dir()?;
    let bash = sill.join("bash.exe");
    let sh = sill.join("sh.exe");
    for target in [&bash, &sh] {
        if !fs.exists(target) {
            return Err(format!(
                "{} is missing; sill-extract must run first",
                target.display()
            ));
        }
    }
    for target in [&bash, &sh] {
        let orig = orig_path(target);
        if !fs.exists(&orig) {
            fs.copy(target, &orig).map_err(text)?;
        }
    }
    let fork_hash = cx.sha256(&fork)?;
    for target in [&bash, &sh] {
        fs.copy(&fork, target).map_err(text)?;
    }
    let record = OverlayRecord {
        fork_bash: fork_hash,
        installed_bash: cx.sha256(&bash)?,
        installed_sh: cx.sha256(&sh)?,
    };
    cx.ports.state.write_overlay(&sill, &record).map_err(text)?;
    Ok(StepOutcome::Ok(
        "overlaid fork bash.exe as bash.exe and sh.exe".to_owned(),
    ))
}
