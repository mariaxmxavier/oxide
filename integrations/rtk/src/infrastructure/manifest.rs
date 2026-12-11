//! Reads the pinned rtk release from `dependencies/rtk/dependency.toml`.
//!
//! The file is embedded at build time. Only the simple subset is parsed:
//! `[section]` headers, comments, and `key = "value"` lines.

use std::collections::HashMap;

use thiserror::Error;

use crate::domain::pin::RtkPin;

const MANIFEST: &str = include_str!("../../../../dependencies/rtk/dependency.toml");
const RELEASE_SECTION: &str = "release";

/// Problem with the pin file.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ManifestError {
    /// A line is neither a section header, a comment, nor `key = "value"`.
    #[error("line {0}: expected key = \"value\"")]
    Syntax(usize),
    /// A required key is missing from `[release]`.
    #[error("[release] is missing `{0}`")]
    Missing(&'static str),
    /// The release URL does not use HTTPS.
    #[error("release url must start with https://: {0}")]
    InsecureUrl(String),
    /// The SHA-256 is not 64 hexadecimal characters.
    #[error("sha256 must be 64 hexadecimal characters")]
    BadSha256,
}

/// Loads the pin embedded in this build.
///
/// # Errors
/// Returns [`ManifestError`] when the embedded file is malformed.
pub fn load_pin() -> Result<RtkPin, ManifestError> {
    parse_pin(MANIFEST)
}

/// Parses the `[release]` section of a pin file.
///
/// # Errors
/// Returns [`ManifestError`] for a malformed line, a missing key, a non-HTTPS
/// URL, or a SHA-256 that is not 64 hexadecimal characters.
pub fn parse_pin(text: &str) -> Result<RtkPin, ManifestError> {
    let mut section = String::new();
    let mut release: HashMap<&str, &str> = HashMap::new();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            name.trim().clone_into(&mut section);
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .ok_or(ManifestError::Syntax(index + 1))?;
        let value = value
            .trim()
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
            .ok_or(ManifestError::Syntax(index + 1))?;
        if section == RELEASE_SECTION {
            release.insert(key.trim(), value);
        }
    }
    let get = |key: &'static str| -> Result<String, ManifestError> {
        release
            .get(key)
            .map(|value| (*value).to_owned())
            .ok_or(ManifestError::Missing(key))
    };
    let url = get("url")?;
    if !url.starts_with("https://") {
        return Err(ManifestError::InsecureUrl(url));
    }
    let sha256 = get("sha256")?.to_ascii_lowercase();
    if sha256.len() != 64 || !sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(ManifestError::BadSha256);
    }
    Ok(RtkPin {
        version: get("version")?,
        url,
        asset: get("asset")?,
        sha256,
        exe: get("exe")?,
    })
}
