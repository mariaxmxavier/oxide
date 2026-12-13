//! Install record: which release is active, and the prior values of the environment variables
//! Oxide changed. Written atomically; the transaction journal restores the previous text.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::context::{Context, text};
use super::payload::Payload;

/// Record schema version written and accepted by this release of `oxide`.
pub const SCHEMA: u32 = 1;

/// Environment variables whose prior value is kept, so uninstall can put it back.
pub const TRACKED_VARIABLES: [&str; 2] = ["OXIDE_TRACE_PATH", "CLAUDE_CODE_GIT_BASH_PATH"];

/// The active installation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallRecord {
    /// Record schema version.
    pub schema: u32,
    /// Release the user environment and agent settings point at.
    pub active: Payload,
    /// Prior value by variable name, kept from the first activation. `None` means absent.
    #[serde(default)]
    pub environment: BTreeMap<String, Option<String>>,
    /// Codex directories that Oxide configured, kept so uninstall and the release checks still
    /// reach them after `CODEX_HOME` changes.
    #[serde(default)]
    pub codex_homes: BTreeSet<PathBuf>,
}

impl InstallRecord {
    /// Builds a record for `active`, keeping the prior environment and Codex directories of an
    /// earlier record.
    #[must_use]
    pub fn for_release(active: Payload, previous: Option<&Self>) -> Self {
        Self {
            schema: SCHEMA,
            active,
            environment: previous.map_or_else(BTreeMap::new, |record| record.environment.clone()),
            codex_homes: previous.map_or_else(BTreeSet::new, |record| record.codex_homes.clone()),
        }
    }

    /// Parses and validates record text.
    ///
    /// # Errors
    /// Returns a message for malformed JSON, an unknown schema or an invalid release.
    pub fn parse(content: &str) -> Result<Self, String> {
        let record: Self = serde_json::from_str(content)
            .map_err(|error| format!("install record is unreadable: {error}"))?;
        if record.schema != SCHEMA {
            return Err(format!(
                "install record schema {} is not supported",
                record.schema
            ));
        }
        record.active.validate_recorded()?;
        Ok(record)
    }

    /// Reads the record of `cx`, or `None` when no install has been recorded.
    ///
    /// # Errors
    /// Returns a message when the record exists but cannot be read or validated.
    pub fn load(cx: &Context<'_>) -> Result<Option<Self>, String> {
        match cx
            .ports
            .state
            .read(&cx.layout.install_record())
            .map_err(text)?
        {
            Some(content) => Self::parse(&content).map(Some),
            None => Ok(None),
        }
    }

    /// Writes the record atomically.
    ///
    /// # Errors
    /// Returns a message when serialization or the write fails.
    pub fn save(&self, cx: &Context<'_>) -> Result<(), String> {
        let mut content = serde_json::to_string_pretty(self).map_err(text)?;
        content.push('\n');
        cx.ports
            .state
            .write(&cx.layout.install_record(), &content)
            .map_err(text)
    }
}

/// Codex directories whose configuration may name a release or an Oxide hook: every directory
/// an earlier install recorded, the default `<home>/.codex` and the current `CODEX_HOME`.
/// Duplicates are removed. The default is always included because installs made before the
/// record listed Codex directories wrote there, whatever `CODEX_HOME` said.
#[must_use]
pub fn codex_homes(cx: &Context<'_>, record: Option<&InstallRecord>) -> Vec<PathBuf> {
    let mut homes: Vec<PathBuf> = record.map_or_else(Vec::new, |record| {
        record.codex_homes.iter().cloned().collect()
    });
    for dir in [cx.layout.home.join(".codex"), cx.codex_home.clone()] {
        if !homes.contains(&dir) {
            homes.push(dir);
        }
    }
    homes
}
