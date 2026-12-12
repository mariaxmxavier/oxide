//! Runtime steps: log layout, recovery, release staging, the active record, the hook helper,
//! the commit point and removal of the active release.

use super::context::{Context, text};
use super::env;
use super::payload;
use super::record::InstallRecord;
use super::transaction::{self, Transaction};
use crate::domain::layout::OXIDE_SHELL;
use crate::domain::outcome::StepOutcome;
use crate::domain::plan::StepCheck;

/// Status check: the logs directory and every ADR 0003 log file exist.
pub fn logs_check(cx: &Context<'_>) -> StepCheck {
    let fs = cx.ports.fs;
    let complete = fs.is_dir(&cx.layout.logs_dir())
        && fs.is_dir(&cx.layout.sessions_dir())
        && cx.layout.log_files().iter().all(|file| fs.exists(file));
    if complete {
        StepCheck::Satisfied
    } else {
        StepCheck::Missing("log layout is incomplete".to_owned())
    }
}

/// Creates the ADR 0003 directories and empty files. Never truncates a log.
///
/// # Errors
/// Returns a message when a directory or file cannot be created.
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

/// Status check: no transaction journal from an interrupted run is waiting for rollback.
///
/// # Errors
/// Returns a message when the step cannot be evaluated or applied.
pub fn recover_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    if transaction::load(cx)?.is_some() {
        return Ok(StepCheck::Missing(
            "an interrupted install is waiting for rollback".to_owned(),
        ));
    }
    Ok(StepCheck::Satisfied)
}

/// Rolls back the journal of an interrupted install, restoring the previously active release.
///
/// # Errors
/// Returns a message when a change cannot be undone; the journal is kept for the next run.
pub fn recover(cx: &Context<'_>) -> Result<StepOutcome, String> {
    match transaction::rollback(cx)? {
        None => Ok(StepOutcome::Skipped("no interrupted install".to_owned())),
        Some(undone) => Ok(StepOutcome::Ok(format!(
            "rolled back {undone} change(s) from an interrupted install"
        ))),
    }
}

/// Status check: the target release exists and passes its checksums.
///
/// # Errors
/// Returns a message when the step cannot be evaluated or applied.
pub fn stage_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    let Some(target) = transaction::target(cx)? else {
        return Ok(StepCheck::Missing(
            "no runtime release is recorded".to_owned(),
        ));
    };
    match target.inspect_in(cx, &target.dir(&cx.layout)) {
        Ok(()) => Ok(StepCheck::Satisfied),
        Err(reason) => Ok(StepCheck::Missing(reason)),
    }
}

/// Builds the locked runtime, stages it as an immutable release and records it as the
/// transaction's candidate. The release is verified before it is published.
///
/// # Errors
/// Returns a message when the build, staging or verification fails.
pub fn stage(cx: &Context<'_>, tx: &mut Transaction<'_, '_>) -> Result<StepOutcome, String> {
    let root = cx.repo_root()?.to_path_buf();
    let sources = payload::build(cx, &root)?;
    let candidate = payload::identify(cx, &sources)?;
    let published = payload::stage(cx, tx, &candidate, &sources)?;
    let id = candidate.id.clone();
    tx.set_candidate(candidate)?;
    if published {
        Ok(StepOutcome::Ok(format!("staged and verified {id}")))
    } else {
        Ok(StepOutcome::Skipped(format!(
            "{id} already staged and verified"
        )))
    }
}

/// Status check: the install record names the target release as active.
///
/// # Errors
/// Returns a message when the step cannot be evaluated or applied.
pub fn record_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    let Some(target) = transaction::target(cx)? else {
        return Ok(StepCheck::Missing(
            "no runtime release is staged".to_owned(),
        ));
    };
    let active = InstallRecord::load(cx)?.map(|record| record.active);
    Ok(if active.as_ref() == Some(&target) {
        StepCheck::Satisfied
    } else {
        StepCheck::Missing(format!("runtime {} is not recorded as active", target.id))
    })
}

/// Writes the install record that names the candidate as active. The journal holds the
/// previous record text, so rollback restores the old active release.
///
/// # Errors
/// Returns a message when the record cannot be written.
pub fn record(cx: &Context<'_>, tx: &Transaction<'_, '_>) -> Result<StepOutcome, String> {
    let candidate = tx.candidate()?.clone();
    let previous = InstallRecord::load(cx)?;
    InstallRecord::for_release(candidate.clone(), previous.as_ref()).save(cx)?;
    Ok(StepOutcome::Ok(format!(
        "active runtime is {}",
        candidate.id
    )))
}

/// Status check: the hook helper at `~/.oxide/bin` matches the active release.
///
/// # Errors
/// Returns a message when the step cannot be evaluated or applied.
pub fn helper_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    let Some(target) = transaction::target(cx)? else {
        return Ok(StepCheck::Missing(
            "no runtime release is staged".to_owned(),
        ));
    };
    let expected = target.helper_digest().map(str::to_owned);
    let current = cx.digest_if_exists(&cx.layout.hook_helper())?;
    if current.is_some() && current == expected {
        Ok(StepCheck::Satisfied)
    } else {
        Ok(StepCheck::Missing(format!(
            "{OXIDE_SHELL} differs from the active release"
        )))
    }
}

/// Publishes the candidate's `oxide-shell.exe` to the stable hook path. The previous file is
/// journaled, so rollback restores it.
///
/// # Errors
/// Returns a message when the file cannot be hashed or replaced.
pub fn publish_helper(
    cx: &Context<'_>,
    tx: &mut Transaction<'_, '_>,
) -> Result<StepOutcome, String> {
    let candidate = tx.candidate()?.clone();
    let target = cx.layout.hook_helper();
    let current = cx.digest_if_exists(&target)?;
    if current.is_some() && current.as_deref() == candidate.helper_digest() {
        return Ok(StepOutcome::Skipped(format!("{OXIDE_SHELL} is current")));
    }
    let staged = candidate.bin_dir(&cx.layout).join(OXIDE_SHELL);
    tx.replace_file(&target, &staged)?;
    Ok(StepOutcome::Ok(format!(
        "published {OXIDE_SHELL} from {}",
        candidate.id
    )))
}

/// Status check: nothing is waiting to be committed and the record names the active release.
///
/// # Errors
/// Returns a message when the step cannot be evaluated or applied.
pub fn commit_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    if transaction::load(cx)?.is_some() {
        return Ok(StepCheck::Missing("install is not committed".to_owned()));
    }
    Ok(StepCheck::Satisfied)
}

/// Commit point: removes the journal once every activation step has succeeded, then removes
/// the superseded release. A failure to remove the old release is a warning, because the new
/// release is already active.
///
/// # Errors
/// Returns a message when the journal cannot be removed.
pub fn commit(cx: &Context<'_>) -> Result<StepOutcome, String> {
    let Some(journal) = transaction::commit(cx)? else {
        return Ok(StepOutcome::Skipped("no install to commit".to_owned()));
    };
    let candidate = journal
        .candidate
        .ok_or_else(|| "transaction has no candidate release".to_owned())?;
    let previous = journal
        .record_before
        .as_deref()
        .and_then(|text| InstallRecord::parse(text).ok())
        .map(|record| record.active)
        .filter(|previous| previous.id != candidate.id);
    if let Some(previous) = previous {
        // An agent that was skipped this run, or an environment left alone under overrides,
        // can still point at the old release.
        if env::referenced(cx, &previous.dir(&cx.layout)) {
            return Ok(StepOutcome::Warn(format!(
                "committed {}; previous release {} kept because it is still referenced",
                candidate.id, previous.id
            )));
        }
        if let Err(reason) = previous.remove(cx) {
            return Ok(StepOutcome::Warn(format!(
                "previous release {} kept: {reason}",
                previous.id
            )));
        }
        return Ok(StepOutcome::Ok(format!(
            "committed {}; removed previous release {}",
            candidate.id, previous.id
        )));
    }
    if journal.changes.is_empty() {
        return Ok(StepOutcome::Skipped(format!(
            "{} already active",
            candidate.id
        )));
    }
    Ok(StepOutcome::Ok(format!("committed {}", candidate.id)))
}

/// Uninstall check: no install record and no hook helper remain.
///
/// # Errors
/// Returns a message when the step cannot be evaluated or applied.
pub fn release_uninstall_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    let present =
        InstallRecord::load(cx)?.is_some() || cx.ports.fs.exists(&cx.layout.hook_helper());
    Ok(if present {
        StepCheck::Missing("an installed runtime release remains".to_owned())
    } else {
        StepCheck::Satisfied
    })
}

/// Uninstall: removes the recorded release's files, the hook helper and finally the record.
///
/// Files whose contents changed since the install are kept and reported. The record is
/// removed last, so an interrupted uninstall is completed by running it again.
///
/// # Errors
/// Returns a message when a recorded file cannot be removed.
pub fn release_uninstall(cx: &Context<'_>) -> Result<StepOutcome, String> {
    let fs = cx.ports.fs;
    let helper = cx.layout.hook_helper();
    let mut kept = Vec::new();
    let record = InstallRecord::load(cx)?;
    cx.check_path(&helper)?;
    let current = cx.digest_if_exists(&helper)?;
    let owned_helper = match &record {
        Some(record) => record.active.helper_digest().map(str::to_owned),
        None => current.clone(),
    };
    if current.is_some() && current == owned_helper {
        fs.remove_file(&helper).map_err(text)?;
    } else if current.is_some() {
        kept.push(format!("{OXIDE_SHELL} was modified and is kept"));
    }
    if let Some(record) = &record {
        record.active.remove(cx)?;
        cx.check_path(&cx.layout.install_record())?;
        fs.remove_file(&cx.layout.install_record()).map_err(text)?;
    }
    let state = cx.ports.state;
    state.prune(&cx.layout.bin_dir()).map_err(text)?;
    state.prune(&cx.layout.releases_dir()).map_err(text)?;
    let removed = record.map_or_else(
        || "no recorded release".to_owned(),
        |record| format!("removed {}", record.active.id),
    );
    if kept.is_empty() {
        Ok(StepOutcome::Ok(removed))
    } else {
        Ok(StepOutcome::Warn(format!("{removed}; {}", kept.join("; "))))
    }
}
