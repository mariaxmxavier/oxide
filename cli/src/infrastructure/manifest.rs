//! `FileManifestSource`: finds the repository root and reads the dependency manifests.
//!
//! Manifests are parsed with `toml_edit`. Only the keys Oxide needs are read; a missing
//! key or a malformed pin is a [`ManifestError`].

use std::path::{Path, PathBuf};

use toml_edit::{DocumentMut, Item};

use crate::application::ports::manifest::{ManifestError, ManifestSource};
use crate::domain::pins::{CodexPin, Pins, SillPin};

/// Sill manifest, relative to the repository root.
const SILL_MANIFEST: &str = "dependencies/sill/dependency.toml";
/// Codex manifest, relative to the repository root.
const CODEX_MANIFEST: &str = "dependencies/codex/dependency.toml";

/// Reads manifests from the repository checkout on disk.
#[derive(Debug, Default, Clone, Copy)]
pub struct FileManifestSource;

impl ManifestSource for FileManifestSource {
    fn repo_root(&self) -> Result<PathBuf, ManifestError> {
        let start = std::env::current_dir()
            .map_err(|err| ManifestError(format!("current directory: {err}")))?;
        start
            .ancestors()
            .find(|dir| is_workspace_root(dir))
            .map(Path::to_path_buf)
            .ok_or_else(|| {
                ManifestError(
                    "no Cargo.toml with [workspace] above the current directory".to_string(),
                )
            })
    }

    fn load_pins(&self, repo_root: &Path) -> Result<Pins, ManifestError> {
        let sill = Manifest::read(repo_root, SILL_MANIFEST)?;
        let codex = Manifest::read(repo_root, CODEX_MANIFEST)?;
        let sha256 = sill.string("release", "sha256")?.to_ascii_lowercase();
        if !is_sha256(&sha256) {
            return Err(ManifestError(format!(
                "{SILL_MANIFEST}: [release] sha256 is not a 64-digit hex digest"
            )));
        }
        Ok(Pins {
            sill: SillPin {
                version: sill.string("release", "version")?,
                fork_url: sill.string("fork", "url")?,
                fork_branch: sill.string("fork", "branch")?,
                fork_commit: sill.string("fork", "commit")?,
                release_url: sill.string("release", "url")?,
                release_sha256: sha256,
                asset: sill.string("release", "asset")?,
                shell_dir: sill.string("release", "shell_dir")?,
            },
            codex: CodexPin {
                policy: codex.string("codex", "policy")?,
                patch_base: codex.string("codex", "patch_base")?,
            },
        })
    }
}

/// A parsed dependency manifest and the name used in error messages.
struct Manifest {
    /// Repository-relative path, for error messages.
    name: &'static str,
    /// Parsed document.
    doc: DocumentMut,
}

impl Manifest {
    /// Reads and parses `root/name`.
    fn read(root: &Path, name: &'static str) -> Result<Self, ManifestError> {
        let path = root.join(name);
        let text = std::fs::read_to_string(&path)
            .map_err(|err| ManifestError(format!("{name}: cannot read: {err}")))?;
        let doc = text
            .parse::<DocumentMut>()
            .map_err(|err| ManifestError(format!("{name}: {err}")))?;
        Ok(Self { name, doc })
    }

    /// Returns the string at `[table] key`.
    fn string(&self, table: &str, key: &str) -> Result<String, ManifestError> {
        self.doc
            .get(table)
            .and_then(Item::as_table)
            .and_then(|section| section.get(key))
            .and_then(Item::as_str)
            .map(str::to_string)
            .ok_or_else(|| ManifestError(format!("{}: missing [{table}] {key}", self.name)))
    }
}

/// True when `dir/Cargo.toml` exists and declares a `[workspace]` table.
fn is_workspace_root(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("Cargo.toml"))
        .ok()
        .and_then(|text| text.parse::<DocumentMut>().ok())
        .is_some_and(|doc| doc.contains_key("workspace"))
}

/// True for exactly 64 ASCII hex digits.
fn is_sha256(value: &str) -> bool {
    value.len() == 64 && value.chars().all(|c| c.is_ascii_hexdigit())
}
