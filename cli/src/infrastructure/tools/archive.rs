//! `TarArchive`: extracts zip archives with `tar.exe`.

use std::fs;
use std::path::Path;

use super::download::run_tool;
use crate::application::ports::download::{Archive, ToolError};
use crate::application::ports::runner::Runner;

/// Name of the extraction tool, as it appears in errors.
const TAR: &str = "tar.exe";

/// Extracts archives with the Windows `tar.exe` (bsdtar, which reads zip files).
pub struct TarArchive<'a> {
    runner: &'a dyn Runner,
}

impl<'a> TarArchive<'a> {
    /// Creates an extractor that runs `tar.exe` through `runner`.
    #[must_use]
    pub const fn new(runner: &'a dyn Runner) -> Self {
        Self { runner }
    }
}

impl Archive for TarArchive<'_> {
    fn extract(
        &self,
        archive: &Path,
        dest: &Path,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<(), ToolError> {
        fs::create_dir_all(dest).map_err(|err| ToolError {
            tool: TAR,
            reason: format!("cannot create {}: {err}", dest.display()),
        })?;
        let args = vec![
            "-xf".to_string(),
            archive.to_string_lossy().into_owned(),
            "-C".to_string(),
            dest.to_string_lossy().into_owned(),
        ];
        run_tool(self.runner, TAR, args, on_line).map(|_| ())
    }
}
