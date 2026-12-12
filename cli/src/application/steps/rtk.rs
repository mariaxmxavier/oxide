//! Installs and verifies the version-pinned native Windows RTK binary.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::application::steps::context::{Context, command, text};
use crate::application::steps::transaction::Transaction;
use crate::domain::env::OXIDE_RTK_PATH;
use crate::domain::outcome::StepOutcome;
use crate::domain::plan::StepCheck;
use crate::domain::rtk::RtkPin;

const CURL: &str = "curl.exe";
const TAR: &str = "tar.exe";
const RTK_LICENSES: [&str; 2] = ["LICENSE", "LICENSE-ENGINE"];
const RTK_RECORD: &str = "install.json";

#[derive(Debug, Serialize, Deserialize)]
struct RtkInstallRecord {
    schema: u32,
    version: String,
    #[serde(default)]
    previous_path: Option<String>,
}

/// Read-only status check for the pinned RTK binary.
///
/// # Errors
/// Returns an error when the pin cannot be read or the installed program cannot be started.
pub fn check(cx: &Context<'_>) -> Result<StepCheck, String> {
    let pin = RtkPin::embedded()?;
    let exe = cx.layout.rtk_exe(&pin.version);
    cx.ports
        .state
        .check_path(&cx.layout.local_app_data, &exe)
        .map_err(text)?;
    if !cx.ports.fs.exists(&exe) {
        return Ok(StepCheck::Missing(format!(
            "pinned RTK {} is not installed",
            pin.version
        )));
    }
    match verify_release(cx, &cx.layout.rtk_release_dir(&pin.version), &pin) {
        Ok(()) => Ok(StepCheck::Satisfied),
        Err(reason) => Ok(StepCheck::Missing(reason)),
    }
}

/// Standalone status includes both the pinned binary and its selected environment path.
///
/// # Errors
/// Returns an error when the pin or environment cannot be read.
pub fn status_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    let installed = check(cx)?;
    if !matches!(installed, StepCheck::Satisfied) || cx.options.has_overrides() {
        return Ok(installed);
    }
    let expected = pinned_exe(&cx.layout)?.display().to_string();
    let selected = cx.ports.env.get_user(OXIDE_RTK_PATH).map_err(text)?;
    Ok(
        if selected.is_some_and(|value| value.eq_ignore_ascii_case(&expected)) {
            StepCheck::Satisfied
        } else {
            StepCheck::Missing(format!(
                "{OXIDE_RTK_PATH} does not select the pinned RTK executable"
            ))
        },
    )
}

/// Downloads the pinned Windows archive, verifies it, stages and checks the binary, then
/// publishes the version directory without changing any agent configuration.
///
/// # Errors
/// Returns an error when download, checksum verification, extraction or binary validation fails.
pub fn install(cx: &Context<'_>) -> Result<StepOutcome, String> {
    let pin = RtkPin::embedded()?;
    let root = cx.layout.rtk_root();
    let release = cx.layout.rtk_release_dir(&pin.version);
    cx.ports
        .state
        .check_path(&cx.layout.local_app_data, &release)
        .map_err(text)?;
    if cx.ports.fs.exists(&release) {
        verify_release(cx, &release, &pin).map_err(|reason| {
            format!(
                "pinned RTK directory already exists but is invalid: {reason}; remove {} and retry",
                release.display()
            )
        })?;
        save_record(cx, &pin.version)?;
        return Ok(StepOutcome::Skipped(format!(
            "RTK {} is already installed",
            pin.version
        )));
    }

    cx.ports.fs.create_dir_all(&root).map_err(text)?;
    let staging = root.join(format!(".staging-{}", pin.version));
    cx.ports.fs.remove_dir_all(&staging).map_err(text)?;
    cx.ports.state.create_dir(&staging).map_err(text)?;
    let staged = stage(cx, &pin, &staging);
    if let Err(reason) = staged {
        let _removed = cx.ports.fs.remove_dir_all(&staging);
        return Err(reason);
    }
    cx.ports
        .state
        .publish_dir(&staging, &release)
        .map_err(text)?;
    save_record(cx, &pin.version)?;
    Ok(StepOutcome::Ok(format!("installed RTK {}", pin.version)))
}

/// Removes Oxide's dedicated RTK version tree. An independent `rtk.exe` under `.oxide/bin`
/// is outside this path and remains untouched.
///
/// # Errors
/// Returns an error when the owned path cannot be checked or removed.
pub fn uninstall(cx: &Context<'_>, restore_user_environment: bool) -> Result<StepOutcome, String> {
    let root = cx.layout.rtk_root();
    cx.ports
        .state
        .check_path(&cx.layout.local_app_data, &root)
        .map_err(text)?;
    let stale_environment = if restore_user_environment {
        restore_environment(cx)?
    } else {
        false
    };
    if !cx.ports.fs.exists(&root) {
        return Ok(if stale_environment {
            StepOutcome::Warn(
                "cleared a stale OXIDE_RTK_PATH; the previous value was not recorded".to_owned(),
            )
        } else {
            StepOutcome::Skipped("RTK is not installed".to_owned())
        });
    }
    cx.ports.fs.remove_dir_all(&root).map_err(text)?;
    cx.ports.state.prune(&root).map_err(text)?;
    Ok(if stale_environment {
        StepOutcome::Warn(
            "removed Oxide's pinned RTK releases and cleared a stale OXIDE_RTK_PATH whose previous value was not recorded".to_owned(),
        )
    } else {
        StepOutcome::Ok("removed Oxide's pinned RTK releases".to_owned())
    })
}

/// Read-only uninstall check.
///
/// # Errors
/// Returns an error when the owned path cannot be checked.
pub fn uninstall_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    let root = cx.layout.rtk_root();
    cx.ports
        .state
        .check_path(&cx.layout.local_app_data, &root)
        .map_err(text)?;
    let env_path = if cx.options.has_overrides() {
        None
    } else {
        cx.ports.env.get_user(OXIDE_RTK_PATH).map_err(text)?
    };
    Ok(
        if cx.ports.fs.exists(&root)
            || env_path.is_some_and(|value| crate::domain::layout::is_within(&value, &root))
        {
            StepCheck::Missing("Oxide's pinned RTK files remain".to_owned())
        } else {
            StepCheck::Satisfied
        },
    )
}

/// Sets the selected path after a standalone `oxide rtk install|update` has verified and
/// published the pinned binary. `oxide install` performs this change in its existing journaled
/// environment step instead.
///
/// # Errors
/// Returns an error when the pin or environment cannot be read or written.
pub fn activate(cx: &Context<'_>, tx: &mut Transaction<'_, '_>) -> Result<(), String> {
    let exe = pinned_exe(&cx.layout)?;
    tx.set_environment(OXIDE_RTK_PATH, Some(&exe.display().to_string()))?;
    Ok(())
}

fn save_record(cx: &Context<'_>, version: &str) -> Result<(), String> {
    let path = cx.layout.rtk_root().join(RTK_RECORD);
    cx.ports
        .state
        .check_path(&cx.layout.local_app_data, &path)
        .map_err(text)?;
    let existing = cx
        .ports
        .state
        .read(&path)
        .map_err(text)?
        .map(|content| serde_json::from_str::<RtkInstallRecord>(&content).map_err(text))
        .transpose()?;
    let previous_path = match existing {
        Some(record) => {
            if record.schema != 1 || !valid_version(&record.version) {
                return Err("RTK install record is invalid".to_owned());
            }
            record.previous_path
        }
        None => cx
            .ports
            .env
            .get_user(OXIDE_RTK_PATH)
            .map_err(text)?
            .filter(|value| !crate::domain::layout::is_within(value, &cx.layout.rtk_root())),
    };
    let record = RtkInstallRecord {
        schema: 1,
        version: version.to_owned(),
        previous_path,
    };
    let mut content = serde_json::to_string_pretty(&record).map_err(text)?;
    content.push('\n');
    cx.ports.state.write(&path, &content).map_err(text)
}

fn restore_environment(cx: &Context<'_>) -> Result<bool, String> {
    let path = cx.layout.rtk_root().join(RTK_RECORD);
    cx.ports
        .state
        .check_path(&cx.layout.local_app_data, &path)
        .map_err(text)?;
    let current = cx.ports.env.get_user(OXIDE_RTK_PATH).map_err(text)?;
    if current
        .as_deref()
        .is_none_or(|value| !crate::domain::layout::is_within(value, &cx.layout.rtk_root()))
    {
        return Ok(false);
    }
    let content = cx.ports.state.read(&path).map_err(text)?;
    let Some(content) = content else {
        cx.ports.env.set_user(OXIDE_RTK_PATH, None).map_err(text)?;
        return Ok(true);
    };
    let record: RtkInstallRecord = serde_json::from_str(&content)
        .map_err(|error| format!("RTK install record is unreadable: {error}"))?;
    if record.schema != 1 || !valid_version(&record.version) {
        return Err(format!(
            "RTK install record is invalid (schema {})",
            record.schema
        ));
    }
    cx.ports
        .env
        .set_user(OXIDE_RTK_PATH, record.previous_path.as_deref())
        .map_err(text)?;
    Ok(false)
}

fn valid_version(version: &str) -> bool {
    !version.is_empty()
        && version
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

fn stage(cx: &Context<'_>, pin: &RtkPin, staging: &Path) -> Result<(), String> {
    let scratch = cx.scratch()?;
    let archive = scratch.path().join(&pin.asset);
    let extracted = scratch.path().join("extract");
    cx.ports.fs.create_dir_all(&extracted).map_err(text)?;
    run(
        cx,
        CURL,
        vec![
            "--fail".to_owned(),
            "--location".to_owned(),
            "--retry".to_owned(),
            "3".to_owned(),
            "--output".to_owned(),
            archive.display().to_string(),
            pin.url.clone(),
        ],
    )?;
    let actual = cx.sha256(&archive)?;
    if actual != pin.sha256 {
        return Err(format!(
            "RTK archive checksum mismatch: expected {}, got {actual}",
            pin.sha256
        ));
    }
    run(
        cx,
        TAR,
        vec![
            "-xf".to_owned(),
            archive.display().to_string(),
            "-C".to_owned(),
            extracted.display().to_string(),
        ],
    )?;

    let binary = extracted.join(&pin.exe);
    verify_binary(cx, &binary, pin)?;
    for name in std::iter::once(pin.exe.as_str()).chain(RTK_LICENSES) {
        let source = extracted.join(name);
        if !cx.ports.fs.exists(&source) {
            return Err(format!("RTK archive is missing {name}"));
        }
        cx.ports
            .state
            .copy(&source, &staging.join(name), false)
            .map_err(text)?;
    }
    verify_binary(cx, &staging.join(&pin.exe), pin)
}

fn verify_release(cx: &Context<'_>, release: &Path, pin: &RtkPin) -> Result<(), String> {
    verify_binary(cx, &release.join(&pin.exe), pin)?;
    for (name, expected) in [
        (RTK_LICENSES[0], pin.license_sha256.as_str()),
        (RTK_LICENSES[1], pin.engine_license_sha256.as_str()),
    ] {
        let path = release.join(name);
        if !cx.ports.fs.exists(&path) {
            return Err(format!(
                "RTK release is missing the retained license file {name}"
            ));
        }
        cx.ports
            .state
            .check_path(&cx.layout.local_app_data, &path)
            .map_err(text)?;
        let actual = cx.sha256(&path)?;
        if actual != expected {
            return Err(format!(
                "RTK license checksum mismatch for {name}: expected {expected}, got {actual}"
            ));
        }
    }
    Ok(())
}

fn verify_binary(cx: &Context<'_>, exe: &Path, pin: &RtkPin) -> Result<(), String> {
    if !cx.ports.fs.exists(exe) {
        return Err(format!("{} is missing", exe.display()));
    }
    let actual_hash = cx.sha256(exe)?;
    if actual_hash != pin.exe_sha256 {
        return Err(format!(
            "RTK executable checksum mismatch: expected {}, got {actual_hash}",
            pin.exe_sha256
        ));
    }
    let (version_code, version_lines) = cx.run(
        &command(
            &exe.display().to_string(),
            vec!["--version".to_owned()],
            None,
        ),
        &mut |_| {},
    )?;
    let version_output = version_lines.join("\n");
    if version_code != 0
        || !version_lines
            .iter()
            .any(|line| line.trim() == format!("rtk {}", pin.version))
    {
        return Err(format!(
            "expected `rtk {}` from --version, got exit {version_code}: {version_output}",
            pin.version
        ));
    }
    Ok(())
}

fn run(cx: &Context<'_>, program: &str, args: Vec<String>) -> Result<(), String> {
    let spec = command(program, args, None);
    let (code, lines) = cx.run(&spec, &mut |line| {
        if cx.options.verbose {
            cx.ports.reporter.child_line(line);
        }
    })?;
    if code == 0 {
        Ok(())
    } else {
        Err(format!(
            "{program} exited {code}: {}",
            lines.last().map_or("(no output)", String::as_str)
        ))
    }
}

/// RTK path selected by the embedded pin.
///
/// # Errors
/// Returns an error when the embedded manifest cannot be parsed.
pub fn pinned_exe(layout: &crate::domain::layout::Layout) -> Result<PathBuf, String> {
    let pin = RtkPin::embedded()?;
    Ok(layout.rtk_exe(&pin.version))
}
