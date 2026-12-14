//! Versioned runtime payload: the immutable set of files that make up one release.
//!
//! A release id is derived from the SHA-256 of the manifest of its files, so identical
//! content always lands in the same directory. A release is staged in a private directory,
//! every file is hashed, `oxide-shell verify` runs against its `bash.exe`, and only then is
//! the directory renamed to its final name. Published releases are never modified.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::context::{Context, command, text};
use super::transaction::{Change, Transaction};
use crate::domain::layout::{Layout, OXIDE_SHELL};

/// Executables of a release, stored as `bin/<name>`.
pub const BINARIES: [&str; 5] = [
    "bash.exe",
    "sh.exe",
    "oxide-brush-engine.exe",
    "oxide-shell.exe",
    OXIDE_CODEX,
];

/// The PATH shim built from `oxide-shell`'s `oxide-codex` binary. Published as `codex.exe`.
pub const OXIDE_CODEX: &str = "oxide-codex.exe";

/// Documents shipped beside the binaries, as (repository path, payload file name).
pub const DOCUMENTS: [(&str, &str); 3] = [
    ("LICENSE", "LICENSE"),
    ("Cargo.lock", "Cargo.lock"),
    (
        "docs/verification/notices/THIRD_PARTY_NOTICES.md",
        "third-party-notices.md",
    ),
];

/// Generated notice table, the document shipped as `third-party-notices.md`.
pub const NOTICE_TABLE: &str = "docs/verification/notices/THIRD_PARTY_NOTICES.md";

/// Directory of the license texts the notice table links to, one `<sha256>.txt` each.
pub const NOTICE_LICENSES: &str = "docs/verification/notices/licenses";

/// Payload-relative directory holding one `<sha256>.txt` per distinct license text.
const LICENSE_PREFIX: &str = "licenses/";

/// Extension of a license text file.
const LICENSE_SUFFIX: &str = ".txt";

/// True when `text` is exactly 64 hexadecimal digits, the shape of a SHA-256 digest.
fn is_digest(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Payload key of the license text with `digest`: `licenses/<sha256>.txt`.
fn license_key(digest: &str) -> String {
    format!("{LICENSE_PREFIX}{digest}{LICENSE_SUFFIX}")
}

/// Digest named by a payload key of the form `licenses/<sha256>.txt`, or `None` for any
/// other key.
fn license_digest(key: &str) -> Option<&str> {
    key.strip_prefix(LICENSE_PREFIX)
        .and_then(|rest| rest.strip_suffix(LICENSE_SUFFIX))
        .filter(|digest| is_digest(digest))
}

/// Digests of every `licenses/<sha256>.txt` link in the notice table, in order of first use.
/// Links that do not name a full digest are ignored, and repeated links count once.
#[must_use]
pub fn license_digests(table: &str) -> Vec<String> {
    let mut digests: Vec<String> = Vec::new();
    let mut rest = table;
    while let Some(at) = rest.find(LICENSE_PREFIX) {
        let tail = rest.get(at + LICENSE_PREFIX.len()..).unwrap_or_default();
        let candidate = tail.get(..64).unwrap_or_default();
        let named = tail.get(64..64 + LICENSE_SUFFIX.len()) == Some(LICENSE_SUFFIX);
        if named && is_digest(candidate) && !digests.iter().any(|known| known == candidate) {
            digests.push(candidate.to_owned());
        }
        rest = tail;
    }
    digests
}

/// Payload file name to its source path in the repository build.
pub type Sources = BTreeMap<String, PathBuf>;

/// Immutable release contents. `files` maps each payload-relative name to its SHA-256.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Payload {
    /// Release identifier, `oxide-` followed by 16 hexadecimal digits.
    pub id: String,
    /// SHA-256 by payload-relative file name, for example `bin/bash.exe`.
    pub files: BTreeMap<String, String>,
}

/// True when `id` has the shape the installer allocates. The check keeps untrusted record
/// content out of path joins.
#[must_use]
pub fn valid_id(id: &str) -> bool {
    id.strip_prefix("oxide-").is_some_and(|suffix| {
        suffix.len() == 16 && suffix.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

impl Payload {
    /// `<home>/.oxide/releases/<id>`.
    #[must_use]
    pub fn dir(&self, layout: &Layout) -> PathBuf {
        layout.release_dir(&self.id)
    }

    /// `<release>/bin/bash.exe`, the path written to `CLAUDE_CODE_GIT_BASH_PATH`.
    #[must_use]
    pub fn bash(&self, layout: &Layout) -> PathBuf {
        self.dir(layout).join("bin").join("bash.exe")
    }

    /// `<release>/bin`, the directory prepended to the user `Path`.
    #[must_use]
    pub fn bin_dir(&self, layout: &Layout) -> PathBuf {
        self.dir(layout).join("bin")
    }

    /// Digest of the release's `oxide-shell.exe`, the file the hook helper must match.
    #[must_use]
    pub fn helper_digest(&self) -> Option<&str> {
        self.files.get("bin/oxide-shell.exe").map(String::as_str)
    }

    /// Digest of the release's `bin/bash.exe` launcher.
    #[must_use]
    pub fn bash_digest(&self) -> Option<&str> {
        self.files.get("bin/bash.exe").map(String::as_str)
    }

    /// Digest of the release's `bin/sh.exe` launcher.
    #[must_use]
    pub fn sh_digest(&self) -> Option<&str> {
        self.files.get("bin/sh.exe").map(String::as_str)
    }

    /// Digest of the release's `bin/oxide-brush-engine.exe`.
    #[must_use]
    pub fn engine_digest(&self) -> Option<&str> {
        self.files
            .get("bin/oxide-brush-engine.exe")
            .map(String::as_str)
    }

    /// Digest of the release's `oxide-codex.exe`, the file the PATH shim must match.
    #[must_use]
    pub fn shim_digest(&self) -> Option<&str> {
        self.files
            .get(&format!("bin/{OXIDE_CODEX}"))
            .map(String::as_str)
    }

    /// Checks the id, that every required file is present, and that every digest is 64 hex
    /// digits. Besides the required files, a record may name license texts, each of the form
    /// `licenses/<sha256>.txt`; records written before the bundle carried them have none.
    ///
    /// # Errors
    /// Returns a message when the record lacks a required file, names an unexpected file or
    /// holds a malformed digest.
    pub fn validate(&self) -> Result<(), String> {
        self.check(false)
    }

    /// Like [`Self::validate`], for a release read back from a record. A release written before
    /// the PATH shim existed has no `bin/oxide-codex.exe`, and it must stay readable for rollback,
    /// retention and the sweep.
    ///
    /// # Errors
    /// Returns a message for the same reasons as [`Self::validate`], except a missing shim.
    pub fn validate_recorded(&self) -> Result<(), String> {
        self.check(true)
    }

    fn check(&self, recorded: bool) -> Result<(), String> {
        let shim = format!("bin/{OXIDE_CODEX}");
        let required = BINARIES
            .iter()
            .map(|name| format!("bin/{name}"))
            .chain(DOCUMENTS.iter().map(|(_, name)| (*name).to_owned()))
            .collect::<Vec<_>>();
        let required_present = required
            .iter()
            .all(|key| self.files.contains_key(key) || (recorded && *key == shim));
        let only_known = self.files.iter().all(|(key, hash)| {
            (required.contains(key) || license_digest(key).is_some()) && is_digest(hash)
        });
        if !valid_id(&self.id) || !required_present || !only_known {
            return Err("invalid runtime release record".to_owned());
        }
        Ok(())
    }

    /// Hashes every file below `dir` and compares it with the recorded digest.
    ///
    /// # Errors
    /// Returns a message for a missing file, a mismatch or a reparse point.
    pub fn inspect_in(&self, cx: &Context<'_>, dir: &Path) -> Result<(), String> {
        self.validate()?;
        for (name, expected) in &self.files {
            let target = dir.join(name);
            cx.check_path(&target)?;
            if cx.sha256(&target)? != *expected {
                return Err(format!(
                    "payload checksum mismatch for {}",
                    target.display()
                ));
            }
        }
        Ok(())
    }

    /// Verifies the files below `dir`, then runs `oxide-shell verify` against its shell.
    ///
    /// # Errors
    /// Returns a message for a checksum mismatch, a process that cannot start or a
    /// verification that exits non-zero.
    pub fn verify_in(&self, cx: &Context<'_>, dir: &Path) -> Result<(), String> {
        self.inspect_in(cx, dir)?;
        let bin = dir.join("bin");
        let mut spec = command(
            &bin.join(OXIDE_SHELL).display().to_string(),
            vec![
                "verify".to_owned(),
                "--shell".to_owned(),
                bin.join("bash.exe").display().to_string(),
                "--log-dir".to_owned(),
                cx.layout.logs_dir().display().to_string(),
                "--no-log".to_owned(),
            ],
            None,
        );
        spec.env
            .push(("OXIDE_TRACE_PATH".to_owned(), String::new()));
        let (code, lines) = cx.run(&spec, &mut |_| {})?;
        if code != 0 {
            return Err(format!(
                "release verification exited {code}: {}",
                last_line(&lines)
            ));
        }
        Ok(())
    }

    /// Removes the recorded files whose contents still match their digest, then prunes the
    /// directories that became empty. A file edited since the install is kept.
    ///
    /// # Errors
    /// Returns the file system error for a file that cannot be removed.
    pub fn remove(&self, cx: &Context<'_>) -> Result<(), String> {
        self.validate_recorded()?;
        let dir = self.dir(&cx.layout);
        for (name, expected) in &self.files {
            let file = dir.join(name);
            cx.check_path(&file)?;
            if cx.ports.fs.exists(&file) && cx.sha256(&file)? == *expected {
                cx.ports.fs.remove_file(&file).map_err(text)?;
            }
        }
        for path in [dir.join("licenses"), dir.join("bin"), dir] {
            cx.ports.state.prune(&path).map_err(text)?;
        }
        Ok(())
    }
}

/// Builds the locked workspace binaries and returns the sources of one release.
///
/// # Errors
/// Returns a message when cargo fails or a source file is missing after the build.
pub fn build(cx: &Context<'_>, root: &Path) -> Result<Sources, String> {
    let args = [
        "+stable",
        "build",
        "--locked",
        "--release",
        "-p",
        "oxide-shell",
        "-p",
        "oxide-runtime",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let spec = command("cargo", args, Some(root.to_owned()));
    let (code, lines) = cx.run(&spec, &mut |line: &str| {
        if cx.options.verbose {
            cx.ports.reporter.child_line(line);
        }
    })?;
    if code != 0 {
        return Err(format!("cargo build exited {code}: {}", last_line(&lines)));
    }
    let mut sources = Sources::new();
    for name in BINARIES {
        sources.insert(
            format!("bin/{name}"),
            root.join("target").join("release").join(name),
        );
    }
    for (source, name) in DOCUMENTS {
        sources.insert(name.to_owned(), root.join(source));
    }
    let table = root.join(NOTICE_TABLE);
    let contents = cx
        .ports
        .state
        .read(&table)
        .map_err(text)?
        .ok_or_else(|| format!("{} is missing after the build", table.display()))?;
    let digests = license_digests(&contents);
    if digests.is_empty() {
        return Err(format!("{} names no license text", table.display()));
    }
    let licenses = root.join(NOTICE_LICENSES);
    for digest in digests {
        sources.insert(
            license_key(&digest),
            licenses.join(format!("{digest}{LICENSE_SUFFIX}")),
        );
    }
    for path in sources.values() {
        if !cx.ports.fs.exists(path) {
            return Err(format!("{} is missing after the build", path.display()));
        }
    }
    Ok(sources)
}

/// Derives the immutable release identity from the digests of the source files.
///
/// # Errors
/// Returns a message when a source cannot be hashed or the manifest cannot be written.
pub fn identify(cx: &Context<'_>, sources: &Sources) -> Result<Payload, String> {
    let mut files = BTreeMap::new();
    for (key, path) in sources {
        files.insert(key.clone(), cx.sha256(path)?);
    }
    let mut manifest = String::new();
    for (key, digest) in &files {
        let _ = writeln!(manifest, "{key} {digest}");
    }
    let scratch = cx.scratch()?;
    let manifest_path = scratch.path().join("manifest.txt");
    cx.ports
        .state
        .write(&manifest_path, &manifest)
        .map_err(text)?;
    let digest = cx.sha256(&manifest_path)?;
    let payload = Payload {
        id: format!("oxide-{}", digest.get(..16).unwrap_or_default()),
        files,
    };
    payload.validate()?;
    Ok(payload)
}

/// Stages `payload` as an immutable release. Returns `true` when it published a new
/// directory and `false` when an identical, verified release already existed.
///
/// The staging directory is verified before it is renamed, and the rename is journaled
/// first so an interruption removes the release on rollback.
///
/// # Errors
/// Returns a message when copying, verification or publication fails. A failed staging
/// directory is removed before returning.
pub fn stage(
    cx: &Context<'_>,
    tx: &mut Transaction<'_, '_>,
    payload: &Payload,
    sources: &Sources,
) -> Result<bool, String> {
    let final_dir = payload.dir(&cx.layout);
    if cx.ports.fs.exists(&final_dir) {
        restore_missing(cx, payload, sources, &final_dir)?;
        payload.verify_in(cx, &final_dir)?;
        return Ok(false);
    }
    let staging = cx
        .layout
        .releases_dir()
        .join(format!(".staging-{}", payload.id));
    cx.ports.fs.remove_dir_all(&staging).map_err(text)?;
    cx.ports.state.create_dir(&staging).map_err(text)?;
    let prepared = copy_and_verify(cx, payload, sources, &staging);
    if let Err(error) = prepared {
        let _removed = cx.ports.fs.remove_dir_all(&staging);
        return Err(error);
    }
    tx.remember(Change::Release {
        id: payload.id.clone(),
        created: true,
    })?;
    cx.ports
        .state
        .publish_dir(&staging, &final_dir)
        .map_err(text)?;
    Ok(true)
}

/// Refills files missing from an existing release, for example one whose removal stopped at a
/// running executable. A file that is present but differs is left for verification to reject.
fn restore_missing(
    cx: &Context<'_>,
    payload: &Payload,
    sources: &Sources,
    dir: &Path,
) -> Result<(), String> {
    for (key, expected) in &payload.files {
        if let Some(present) = cx.digest_if_exists(&dir.join(key))?
            && present != *expected
        {
            return Ok(());
        }
    }
    for (key, source) in sources {
        let file = dir.join(key);
        if !cx.ports.fs.exists(&file) {
            cx.check_path(&file)?;
            cx.ports.state.copy(source, &file, false).map_err(text)?;
        }
    }
    Ok(())
}

/// Copies every source into `staging` and verifies the copy before publication.
fn copy_and_verify(
    cx: &Context<'_>,
    payload: &Payload,
    sources: &Sources,
    staging: &Path,
) -> Result<(), String> {
    for (key, source) in sources {
        cx.ports.fs.copy(source, &staging.join(key)).map_err(text)?;
    }
    payload.verify_in(cx, staging)
}

/// Last non-blank line of child output, or a placeholder when there was none.
#[must_use]
pub fn last_line(lines: &[String]) -> &str {
    lines
        .iter()
        .rev()
        .map(|line| line.trim())
        .find(|line| !line.is_empty())
        .unwrap_or("no output")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digest(byte: char) -> String {
        byte.to_string().repeat(64)
    }

    fn complete(license: &str) -> Payload {
        let mut files: BTreeMap<String, String> = BINARIES
            .iter()
            .map(|name| (format!("bin/{name}"), digest('1')))
            .collect();
        for (_, name) in DOCUMENTS {
            files.insert(name.to_owned(), digest('2'));
        }
        files.insert(license.to_owned(), digest('3'));
        Payload {
            id: "oxide-0123456789abcdef".to_owned(),
            files,
        }
    }

    #[test]
    fn license_digests_reads_each_link_once_in_order() {
        let table = format!(
            "| a | `licenses/{}.txt` |\n| b | `licenses/{}.txt` |\n| a again | `licenses/{}.txt` |",
            digest('a'),
            digest('b'),
            digest('a')
        );
        assert_eq!(license_digests(&table), vec![digest('a'), digest('b')]);
    }

    #[test]
    fn license_digests_ignores_links_that_do_not_name_a_full_digest() {
        let short = "`licenses/abc.txt`";
        let not_hex = format!("`licenses/{}.txt`", "g".repeat(64));
        let wrong_suffix = format!("`licenses/{}.md`", digest('a'));
        let truncated = format!("`licenses/{}`", "a".repeat(63));
        let table = [short, &not_hex, &wrong_suffix, &truncated].join("\n");
        assert_eq!(license_digests(&table), Vec::<String>::new());
    }

    #[test]
    fn license_digests_of_an_empty_table_is_empty() {
        assert_eq!(license_digests(""), Vec::<String>::new());
        assert_eq!(license_digests("no links here"), Vec::<String>::new());
    }

    #[test]
    fn a_record_with_license_texts_is_valid() {
        let payload = complete(&format!("licenses/{}.txt", digest('a')));
        assert!(payload.validate().is_ok());
    }

    #[test]
    fn a_record_without_license_texts_is_still_valid() {
        let mut payload = complete("licenses/x");
        payload.files.remove("licenses/x");
        assert!(payload.validate().is_ok());
    }

    #[test]
    fn a_recorded_release_without_the_shim_is_readable_but_a_new_one_is_not() {
        let mut payload = complete("licenses/x");
        payload.files.remove("licenses/x");
        payload.files.remove(&format!("bin/{OXIDE_CODEX}"));
        assert!(payload.validate_recorded().is_ok());
        assert!(payload.validate().is_err());
    }

    #[test]
    fn a_record_missing_a_required_file_is_rejected() {
        let mut payload = complete("licenses/x");
        payload.files.remove("bin/oxide-shell.exe");
        assert!(payload.validate().is_err());
    }

    #[test]
    fn a_record_with_an_unexpected_file_is_rejected() {
        let mut payload = complete("licenses/x");
        payload.files.remove("licenses/x");
        payload.files.insert("extra.txt".to_owned(), digest('4'));
        assert!(payload.validate().is_err());
    }

    #[test]
    fn a_license_key_with_a_path_escape_is_rejected() {
        let payload = complete(&format!("licenses/../{}.txt", digest('a')));
        assert!(payload.validate().is_err());
    }

    #[test]
    fn a_malformed_digest_is_rejected() {
        let mut payload = complete(&format!("licenses/{}.txt", digest('a')));
        payload
            .files
            .insert("LICENSE".to_owned(), "not-a-digest".to_owned());
        assert!(payload.validate().is_err());
    }
}
