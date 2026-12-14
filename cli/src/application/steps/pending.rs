//! Pending releases: superseded or retired releases that a commit or an uninstall could not
//! remove, because an agent configuration or the user environment still named them.
//!
//! They are listed in `<home>/.oxide/pending-releases.json`. Every commit and every uninstall
//! sweeps the list: a release nothing names any more is removed, and the active release is never
//! removed from it. The list is written before the commit point, so an interruption cannot forget
//! a kept release.

use serde::{Deserialize, Serialize};

use super::context::{Context, text};
use super::env;
use super::payload::Payload;

/// Pending-list schema version.
pub const SCHEMA: u32 = 1;

/// On-disk form of the pending list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Pending {
    /// Pending-list schema version.
    schema: u32,
    /// Releases waiting to be removed.
    releases: Vec<Payload>,
}

/// Result of one sweep: the releases removed, and each release kept with its reason.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Sweep {
    /// Identifiers of releases removed by this sweep.
    pub removed: Vec<String>,
    /// One message per release that stays pending.
    pub kept: Vec<String>,
}

/// Reads the pending releases; empty when the list does not exist.
///
/// # Errors
/// Returns a message when the list exists but cannot be parsed or validated.
pub fn load(cx: &Context<'_>) -> Result<Vec<Payload>, String> {
    let Some(content) = cx
        .ports
        .state
        .read(&cx.layout.pending_releases())
        .map_err(text)?
    else {
        return Ok(Vec::new());
    };
    let pending: Pending = serde_json::from_str(&content)
        .map_err(|error| format!("pending release list is unreadable: {error}"))?;
    if pending.schema != SCHEMA {
        return Err(format!(
            "pending release list schema {} is not supported",
            pending.schema
        ));
    }
    for release in &pending.releases {
        release.validate_recorded()?;
    }
    Ok(pending.releases)
}

/// Writes the list, or removes the file when nothing is pending.
fn save(cx: &Context<'_>, releases: &[Payload]) -> Result<(), String> {
    let path = cx.layout.pending_releases();
    if releases.is_empty() {
        if cx.ports.fs.exists(&path) {
            cx.check_path(&path)?;
            cx.ports.fs.remove_file(&path).map_err(text)?;
        }
        return Ok(());
    }
    let pending = Pending {
        schema: SCHEMA,
        releases: releases.to_vec(),
    };
    let mut content = serde_json::to_string_pretty(&pending).map_err(text)?;
    content.push('\n');
    cx.ports.state.write(&path, &content).map_err(text)
}

/// Adds `release` to the pending list. A release already listed is not added twice.
///
/// # Errors
/// Returns a message when the list cannot be read or written.
pub fn retain(cx: &Context<'_>, release: &Payload) -> Result<(), String> {
    let mut releases = load(cx)?;
    if releases.iter().any(|known| known.id == release.id) {
        return Ok(());
    }
    releases.push(release.clone());
    save(cx, &releases)
}

/// Removes every pending release that nothing names any more. The release `active` is dropped
/// from the list without being removed, because it is the one in use.
///
/// # Errors
/// Returns a message when the list cannot be read or rewritten. A release that cannot be
/// removed stays listed and is reported in [`Sweep::kept`].
pub fn sweep(cx: &Context<'_>, active: Option<&Payload>) -> Result<Sweep, String> {
    sweep_holding(cx, active, None)
}

/// Like [`sweep`], but a release whose id is `hold` is kept listed for a later sweep. Used for
/// the release a still-running agent session may be using as its shell.
///
/// # Errors
/// Returns a message when the list cannot be read or rewritten.
pub fn sweep_holding(
    cx: &Context<'_>,
    active: Option<&Payload>,
    hold: Option<&str>,
) -> Result<Sweep, String> {
    let listed = load(cx)?;
    let mut result = Sweep::default();
    let mut remaining = Vec::new();
    for release in &listed {
        if active.is_some_and(|active| active.id == release.id) {
            continue;
        }
        if hold == Some(release.id.as_str()) {
            result.kept.push(format!(
                "{} kept for one more install: sessions may still use it",
                release.id
            ));
            remaining.push(release.clone());
            continue;
        }
        if env::referenced(cx, &release.dir(&cx.layout)) {
            result
                .kept
                .push(format!("{} kept: still referenced", release.id));
            remaining.push(release.clone());
            continue;
        }
        match release.remove(cx) {
            Ok(()) => result.removed.push(release.id.clone()),
            Err(reason) => {
                result.kept.push(format!("{} kept: {reason}", release.id));
                remaining.push(release.clone());
            }
        }
    }
    if remaining.len() != listed.len() {
        save(cx, &remaining)?;
    }
    Ok(result)
}
