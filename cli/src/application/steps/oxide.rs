//! Runtime steps: log layout, recovery, release staging, the active record, the hook helper,
//! the commit point and removal of the active release.

use std::path::Path;

use super::context::{Context, text};
use super::payload::{self, OXIDE_CODEX, Payload};
use super::pending;
use super::record::InstallRecord;
use super::transaction::{self, Transaction};
use crate::domain::env::CLAUDE_CODE_GIT_BASH_PATH;
use crate::domain::layout::OXIDE_SHELL;
use crate::domain::outcome::StepOutcome;
use crate::domain::plan::StepCheck;

/// The files of the stable Oxide shell directory: file name, and the digest the active release
/// names for it.
type StableFile = (&'static str, fn(&Payload) -> Option<&str>);

const STABLE_SHELL: [StableFile; 3] = [
    ("bash.exe", Payload::bash_digest),
    ("sh.exe", Payload::sh_digest),
    ("oxide-brush-engine.exe", Payload::engine_digest),
];

/// Name of the PATH shim inside `~/.oxide/bin`, for messages.
const CODEX_SHIM: &str = "codex.exe";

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
    let mut next = InstallRecord::for_release(candidate.clone(), previous.as_ref());
    // Remember the Codex directory this install configures, so later runs can still find it.
    next.codex_homes.insert(cx.codex_home.clone());
    next.save(cx)?;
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
    let helper = binary_check(
        cx,
        &cx.layout.hook_helper(),
        OXIDE_SHELL,
        Payload::helper_digest,
    )?;
    if helper != StepCheck::Satisfied {
        return Ok(helper);
    }
    for (name, digest_of) in STABLE_SHELL {
        let check = binary_check(
            cx,
            &cx.layout.stable_shell_dir().join(name),
            &format!("oxide/{name}"),
            digest_of,
        )?;
        if check != StepCheck::Satisfied {
            return Ok(check);
        }
    }
    Ok(StepCheck::Satisfied)
}

/// Status check: the PATH shim at `~/.oxide/bin/codex.exe` matches the active release.
///
/// # Errors
/// Returns a message when the step cannot be evaluated.
pub fn shim_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    binary_check(
        cx,
        &cx.layout.codex_shim(),
        CODEX_SHIM,
        Payload::shim_digest,
    )
}

/// Status check: `target` exists with the digest that `digest_of` names in the active release.
fn binary_check(
    cx: &Context<'_>,
    target: &Path,
    label: &str,
    digest_of: fn(&Payload) -> Option<&str>,
) -> Result<StepCheck, String> {
    let Some(release) = transaction::target(cx)? else {
        return Ok(StepCheck::Missing(
            "no runtime release is staged".to_owned(),
        ));
    };
    let expected = digest_of(&release).map(str::to_owned);
    let current = cx.digest_if_exists(target)?;
    if current.is_some() && current == expected {
        Ok(StepCheck::Satisfied)
    } else {
        Ok(StepCheck::Missing(format!(
            "{label} differs from the active release"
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
    let mut outcome = publish_binary(
        cx,
        tx,
        &cx.layout.hook_helper(),
        OXIDE_SHELL,
        Payload::helper_digest,
    )?;
    for (name, digest_of) in STABLE_SHELL {
        let published = publish_binary(
            cx,
            tx,
            &cx.layout.stable_shell_dir().join(name),
            name,
            digest_of,
        )?;
        if matches!(published, StepOutcome::Ok(_)) {
            outcome = published;
        }
    }
    Ok(outcome)
}

/// Publishes the candidate's `oxide-codex.exe` as `~/.oxide/bin/codex.exe`. Journaled like the
/// hook helper.
///
/// # Errors
/// Returns a message when the file cannot be hashed or replaced.
pub fn publish_codex_shim(
    cx: &Context<'_>,
    tx: &mut Transaction<'_, '_>,
) -> Result<StepOutcome, String> {
    publish_binary(
        cx,
        tx,
        &cx.layout.codex_shim(),
        OXIDE_CODEX,
        Payload::shim_digest,
    )
}

/// Replaces `target` with the candidate's `source` binary unless the digest already matches.
fn publish_binary(
    cx: &Context<'_>,
    tx: &mut Transaction<'_, '_>,
    target: &Path,
    source: &str,
    digest_of: fn(&Payload) -> Option<&str>,
) -> Result<StepOutcome, String> {
    let candidate = tx.candidate()?.clone();
    let current = cx.digest_if_exists(target)?;
    if current.is_some() && current.as_deref() == digest_of(&candidate) {
        return Ok(StepOutcome::Skipped(format!("{source} is current")));
    }
    let staged = candidate.bin_dir(&cx.layout).join(source);
    tx.replace_file(target, &staged)?;
    Ok(StepOutcome::Ok(format!(
        "published {source} from {}",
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

/// Commit point: ends the journal once every activation step has succeeded, then sweeps the
/// pending releases.
///
/// The superseded release is listed as pending before the journal is removed, so an interruption
/// at any point cannot leak it. The sweep then removes every pending release that nothing names
/// any more, which includes the superseded release when no agent or environment still points at
/// it. A release that is still named stays listed and is reported as a warning.
///
/// # Errors
/// Returns a message when the journal or the pending list cannot be read or written.
pub fn commit(cx: &Context<'_>) -> Result<StepOutcome, String> {
    let journal = transaction::load(cx)?;
    let previous = match &journal {
        Some(journal) => superseded(journal)?,
        None => None,
    };
    if let Some(previous) = &previous {
        pending::retain(cx, previous)?;
    }
    let committed = transaction::commit(cx)?;

    let active = InstallRecord::load(cx)?.map(|record| record.active);
    // Sessions started before the shell path became stable still hold the old release path in
    // their environment, so the release this install left behind survives one more install.
    let hold = match (&journal, &previous) {
        (Some(journal), Some(previous)) if switched_off(cx, journal, previous) => {
            Some(previous.id.clone())
        }
        _ => None,
    };
    let sweep = pending::sweep_holding(cx, active.as_ref(), hold.as_deref())?;
    let mut parts = Vec::new();
    if let Some(journal) = &committed
        && !journal.changes.is_empty()
        && let Some(candidate) = &journal.candidate
    {
        parts.push(format!("committed {}", candidate.id));
    }
    parts.extend(
        sweep
            .removed
            .iter()
            .map(|id| format!("removed superseded release {id}")),
    );

    if hold.is_none() && !sweep.kept.is_empty() {
        parts.extend(sweep.kept);
        return Ok(StepOutcome::Warn(parts.join("; ")));
    }
    if !parts.is_empty() {
        return Ok(StepOutcome::Ok(parts.join("; ")));
    }
    Ok(match &committed {
        Some(journal) => StepOutcome::Skipped(format!(
            "{} already active",
            journal.candidate.as_ref().map_or("", |c| c.id.as_str())
        )),
        None => StepOutcome::Skipped("no install to commit".to_owned()),
    })
}

/// True when this install replaced a shell path that named `previous` with another value.
fn switched_off(cx: &Context<'_>, journal: &transaction::Journal, previous: &Payload) -> bool {
    journal.changes.iter().any(|change| {
        matches!(change, transaction::Change::Environment { name, before: Some(before), .. }
            if name == CLAUDE_CODE_GIT_BASH_PATH
                && crate::domain::layout::is_within(before, &previous.dir(&cx.layout)))
    })
}

/// The release an install supersedes: the active release of the record that was in place when
/// the journal began, unless it is the candidate itself.
fn superseded(journal: &transaction::Journal) -> Result<Option<Payload>, String> {
    let candidate = journal
        .candidate
        .as_ref()
        .ok_or_else(|| "transaction has no candidate release".to_owned())?;
    Ok(journal
        .record_before
        .as_deref()
        .and_then(|text| InstallRecord::parse(text).ok())
        .map(|record| record.active)
        .filter(|previous| previous.id != candidate.id))
}

/// Uninstall check: no install record, no hook helper and no pending release remains.
///
/// # Errors
/// Returns a message when the step cannot be evaluated or applied.
pub fn release_uninstall_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    let present = InstallRecord::load(cx)?.is_some()
        || cx.ports.fs.exists(&cx.layout.hook_helper())
        || cx.ports.fs.exists(&cx.layout.codex_shim())
        || cx.ports.fs.exists(&cx.layout.stable_bash())
        || !pending::load(cx)?.is_empty();
    Ok(if present {
        StepCheck::Missing("an installed runtime release remains".to_owned())
    } else {
        StepCheck::Satisfied
    })
}

/// Removes `path` only when its digest is one an Oxide release (recorded or pending) names for
/// it. A file that was edited, or that no record explains, is kept and noted in `kept`.
fn remove_owned(
    cx: &Context<'_>,
    path: &Path,
    label: &str,
    (record, pending_releases): (Option<&InstallRecord>, &[Payload]),
    digest_of: fn(&Payload) -> Option<&str>,
    kept: &mut Vec<String>,
) -> Result<(), String> {
    cx.check_path(path)?;
    let Some(digest) = cx.digest_if_exists(path)? else {
        return Ok(());
    };
    let owned: Vec<&str> = record
        .iter()
        .map(|record| &record.active)
        .chain(pending_releases.iter())
        .filter_map(|release| digest_of(release))
        .collect();
    if owned.contains(&digest.as_str()) {
        cx.ports.fs.remove_file(path).map_err(text)?;
    } else if record.is_some() {
        kept.push(format!("{label} was modified and is kept"));
    } else {
        kept.push(format!(
            "{label} is not provably Oxide's (no install record names it) and is kept"
        ));
    }
    Ok(())
}

/// Uninstall: removes the recorded release's files, the hook helper and finally the record,
/// then removes every pending release that nothing names any more.
///
/// The hook helper is removed only when it is provably Oxide's: its digest equals the helper of
/// the recorded release or of a pending release. Without an install record nothing else proves
/// ownership, so the helper is kept and reported. Files whose contents changed since the install
/// are kept and reported. The record is removed last, so an interrupted uninstall is completed by
/// running it again.
///
/// # Errors
/// Returns a message when a recorded file cannot be removed.
pub fn release_uninstall(cx: &Context<'_>) -> Result<StepOutcome, String> {
    let fs = cx.ports.fs;
    let mut kept = Vec::new();
    let record = InstallRecord::load(cx)?;
    let pending_releases = pending::load(cx)?;
    remove_owned(
        cx,
        &cx.layout.hook_helper(),
        OXIDE_SHELL,
        (record.as_ref(), pending_releases.as_slice()),
        Payload::helper_digest,
        &mut kept,
    )?;
    for (name, digest_of) in STABLE_SHELL {
        remove_owned(
            cx,
            &cx.layout.stable_shell_dir().join(name),
            &format!("oxide/{name}"),
            (record.as_ref(), pending_releases.as_slice()),
            digest_of,
            &mut kept,
        )?;
    }
    remove_owned(
        cx,
        &cx.layout.codex_shim(),
        CODEX_SHIM,
        (record.as_ref(), pending_releases.as_slice()),
        Payload::shim_digest,
        &mut kept,
    )?;
    if let Some(record) = &record {
        record.active.remove(cx)?;
        cx.check_path(&cx.layout.install_record())?;
        fs.remove_file(&cx.layout.install_record()).map_err(text)?;
    }
    let sweep = pending::sweep(cx, None)?;
    let state = cx.ports.state;
    state.prune(&cx.layout.stable_shell_dir()).map_err(text)?;
    state.prune(&cx.layout.bin_dir()).map_err(text)?;
    state.prune(&cx.layout.releases_dir()).map_err(text)?;
    let mut parts = vec![record.map_or_else(
        || "no recorded release".to_owned(),
        |record| format!("removed {}", record.active.id),
    )];
    parts.extend(
        sweep
            .removed
            .iter()
            .map(|id| format!("removed retained release {id}")),
    );
    kept.extend(sweep.kept);
    if kept.is_empty() {
        Ok(StepOutcome::Ok(parts.join("; ")))
    } else {
        parts.extend(kept);
        Ok(StepOutcome::Warn(parts.join("; ")))
    }
}
