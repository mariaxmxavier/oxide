//! Install transaction journal: a write-ahead record of every change an install makes, so an
//! interrupted or failed install can be rolled back to the previous active release.
//!
//! The journal lives at `<home>/.oxide/install-transaction.json` and is written atomically
//! before each change is applied. Rollback replays the changes in reverse, restores the
//! install record text captured when the journal began, and removes the journal only when
//! every change has been undone. A failed rollback keeps the journal so the next run retries.
//! The `Recover` step performs that retry at the start of every install and uninstall.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::context::{Context, text};
use super::env;
use super::payload::Payload;
use super::record::InstallRecord;

/// Journal schema version.
pub const SCHEMA: u32 = 1;

/// One reversible change made by an install.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Change {
    /// A release directory published under `releases/`. `created` is false when an identical
    /// release already existed, in which case rollback leaves it alone.
    Release {
        /// Release identifier.
        id: String,
        /// Whether this run published the directory.
        created: bool,
    },
    /// A file replaced in place. `backup` is `None` when the file did not exist before.
    File {
        /// File that was replaced.
        target: PathBuf,
        /// Copy of the previous content, kept until the transaction ends.
        backup: Option<PathBuf>,
        /// Digest of the content the transaction wrote, to detect a later edit.
        #[serde(default)]
        written: Option<String>,
    },
    /// A user environment variable that was set.
    Environment {
        /// Variable name.
        name: String,
        /// Value before the change; `None` when absent.
        before: Option<String>,
        /// Value after the change; `None` when removed.
        after: Option<String>,
    },
}

/// The journal of one in-flight install.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    /// Journal schema version.
    pub schema: u32,
    /// Transaction identifier, used to name its backup directory.
    pub transaction: String,
    /// Exact install record text before the transaction; `None` when no record existed.
    pub record_before: Option<String>,
    /// Release this transaction activates.
    pub candidate: Option<Payload>,
    /// Changes in the order they were journaled.
    pub changes: Vec<Change>,
}

/// An open transaction that journals each change before applying it.
pub struct Transaction<'c, 'p> {
    cx: &'c Context<'p>,
    journal: Journal,
}

impl<'c, 'p> Transaction<'c, 'p> {
    /// Opens the transaction on disk, starting a new journal when none exists.
    ///
    /// # Errors
    /// Returns a message when an existing journal is unreadable or a new one cannot be
    /// written.
    pub fn open(cx: &'c Context<'p>) -> Result<Self, String> {
        if let Some(journal) = load(cx)? {
            return Ok(Self { cx, journal });
        }
        let record_before = cx
            .ports
            .state
            .read(&cx.layout.install_record())
            .map_err(text)?;
        let transaction: String = cx
            .ports
            .clock
            .now_rfc3339_millis()
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect();
        let transaction_handle = Self {
            cx,
            journal: Journal {
                schema: SCHEMA,
                transaction,
                record_before,
                candidate: None,
                changes: Vec::new(),
            },
        };
        transaction_handle.save()?;
        Ok(transaction_handle)
    }

    /// The release this transaction activates.
    ///
    /// # Errors
    /// Returns a message when no candidate was staged in this transaction.
    pub fn candidate(&self) -> Result<&Payload, String> {
        self.journal
            .candidate
            .as_ref()
            .ok_or_else(|| "no runtime release is staged for this install".to_owned())
    }

    /// Records the release this transaction activates.
    ///
    /// # Errors
    /// Returns a message when the journal cannot be written.
    pub fn set_candidate(&mut self, payload: Payload) -> Result<(), String> {
        self.journal.candidate = Some(payload);
        self.save()
    }

    /// Journals `change` before the caller applies it.
    ///
    /// # Errors
    /// Returns a message when the journal cannot be written.
    pub fn remember(&mut self, change: Change) -> Result<(), String> {
        self.journal.changes.push(change);
        self.save()
    }

    /// Replaces `target` with the contents of `staged`, keeping a backup of the old file.
    ///
    /// # Errors
    /// Returns a message for a reparse point, a failed backup or a failed replacement.
    pub fn replace_file(&mut self, target: &Path, staged: &Path) -> Result<(), String> {
        self.cx.check_path(target)?;
        let backup = if self.cx.ports.fs.exists(target) {
            let path = self
                .backup_dir()
                .join(format!("file-{}.bak", self.journal.changes.len()));
            self.cx
                .ports
                .state
                .copy(target, &path, false)
                .map_err(text)?;
            Some(path)
        } else {
            None
        };
        let written = Some(self.cx.sha256(staged)?);
        self.remember(Change::File {
            target: target.to_path_buf(),
            backup,
            written,
        })?;
        self.cx.ports.state.copy(staged, target, true).map_err(text)
    }

    /// Sets a user environment variable, journaling the prior value first.
    ///
    /// Returns `false` without journaling when the value is already correct.
    ///
    /// # Errors
    /// Returns a message when the variable cannot be read or written.
    pub fn set_environment(&mut self, name: &str, after: Option<&str>) -> Result<bool, String> {
        let before = self.cx.ports.env.get_user(name).map_err(text)?;
        if before.as_deref() == after {
            return Ok(false);
        }
        self.remember(Change::Environment {
            name: name.to_owned(),
            before,
            after: after.map(str::to_owned),
        })?;
        self.cx.ports.env.set_user(name, after).map_err(text)?;
        Ok(true)
    }

    /// The install record text captured when this transaction began.
    #[must_use]
    pub fn record_before(&self) -> Option<&str> {
        self.journal.record_before.as_deref()
    }

    fn backup_dir(&self) -> PathBuf {
        self.cx.layout.backups_dir().join(&self.journal.transaction)
    }

    fn save(&self) -> Result<(), String> {
        let mut content = serde_json::to_string_pretty(&self.journal).map_err(text)?;
        content.push('\n');
        self.cx
            .ports
            .state
            .write(&self.cx.layout.journal(), &content)
            .map_err(text)
    }
}

/// The release the installation is converging on: the candidate of an install in progress,
/// otherwise the recorded active release. `None` when nothing has been installed.
///
/// # Errors
/// Returns a message when the journal or the install record cannot be read.
pub fn target(cx: &Context<'_>) -> Result<Option<Payload>, String> {
    if let Some(candidate) = load(cx)?.and_then(|journal| journal.candidate) {
        return Ok(Some(candidate));
    }
    Ok(InstallRecord::load(cx)?.map(|record| record.active))
}

/// Reads the journal, or `None` when no transaction is in flight.
///
/// # Errors
/// Returns a message when the journal exists but cannot be parsed or has another schema.
pub fn load(cx: &Context<'_>) -> Result<Option<Journal>, String> {
    let Some(content) = cx.ports.state.read(&cx.layout.journal()).map_err(text)? else {
        return Ok(None);
    };
    let journal: Journal = serde_json::from_str(&content)
        .map_err(|error| format!("install transaction journal is unreadable: {error}"))?;
    if journal.schema != SCHEMA {
        return Err(format!(
            "install transaction schema {} is not supported",
            journal.schema
        ));
    }
    Ok(Some(journal))
}

/// Undoes every journaled change in reverse order and restores the install record.
///
/// Returns `None` when no transaction was in flight, otherwise the number of changes that were
/// undone. When any undo fails the journal and its backups are kept, so the next run can retry
/// the same rollback.
///
/// # Errors
/// Returns a message that lists each change that could not be undone.
pub fn rollback(cx: &Context<'_>) -> Result<Option<usize>, String> {
    let Some(journal) = load(cx)? else {
        return Ok(None);
    };
    let mut failures = Vec::new();
    for change in journal.changes.iter().rev() {
        if let Err(error) = undo(cx, &journal.transaction, change) {
            failures.push(error);
        }
    }
    let restored = match &journal.record_before {
        Some(content) => cx
            .ports
            .state
            .write(&cx.layout.install_record(), content)
            .map_err(text),
        None => cx
            .ports
            .fs
            .remove_file(&cx.layout.install_record())
            .map_err(text),
    };
    if let Err(error) = restored {
        failures.push(error);
    }
    if !failures.is_empty() {
        return Err(format!(
            "rollback incomplete, journal kept for retry: {}",
            failures.join("; ")
        ));
    }
    let backups = cx.layout.backups_dir().join(&journal.transaction);
    cx.ports.fs.remove_dir_all(&backups).map_err(text)?;
    cx.ports
        .fs
        .remove_file(&cx.layout.journal())
        .map_err(text)?;
    Ok(Some(journal.changes.len()))
}

/// Ends the transaction after activation succeeded: removes the journal and returns it.
///
/// # Errors
/// Returns a message when the journal exists but cannot be removed.
pub fn commit(cx: &Context<'_>) -> Result<Option<Journal>, String> {
    let Some(journal) = load(cx)? else {
        return Ok(None);
    };
    cx.ports
        .fs
        .remove_file(&cx.layout.journal())
        .map_err(text)?;
    Ok(Some(journal))
}

/// Copies a file that changed after the transaction wrote it to a sibling, so restoring the
/// backup cannot lose an edit made between an interrupted install and its recovery.
fn preserve_edit(
    cx: &Context<'_>,
    transaction: &str,
    target: &Path,
    backup: Option<&Path>,
    written: Option<&str>,
) -> Result<(), String> {
    let (Some(current), Some(written)) = (cx.digest_if_exists(target)?, written) else {
        return Ok(());
    };
    let previous = match backup {
        Some(path) => cx.digest_if_exists(path)?,
        None => None,
    };
    if current == written || previous.as_ref() == Some(&current) {
        return Ok(());
    }
    let mut name = target.as_os_str().to_owned();
    name.push(format!(".oxide-preserved-{transaction}"));
    let copy = PathBuf::from(name);
    cx.ports.state.copy(target, &copy, true).map_err(text)?;
    cx.ports.reporter.message(&format!(
        "{} changed after the interrupted install; your version was saved to {}",
        target.display(),
        copy.display()
    ));
    Ok(())
}

/// Undoes one change.
fn undo(cx: &Context<'_>, transaction: &str, change: &Change) -> Result<(), String> {
    match change {
        Change::Environment {
            name,
            before,
            after,
        } => env::restore_variable(cx, name, before.as_deref(), after.as_deref()),
        Change::File {
            target,
            backup,
            written,
        } => {
            preserve_edit(
                cx,
                transaction,
                target,
                backup.as_deref(),
                written.as_deref(),
            )?;
            match backup {
                Some(path) => cx.ports.state.copy(path, target, true).map_err(text),
                None => cx.ports.fs.remove_file(target).map_err(text),
            }
        }
        Change::Release { id, created } => {
            if !created {
                return Ok(());
            }
            let dir = cx.layout.release_dir(id);
            cx.check_path(&dir)?;
            cx.ports.fs.remove_dir_all(&dir).map_err(text)
        }
    }
}
