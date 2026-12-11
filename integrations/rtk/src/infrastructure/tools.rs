//! Download, hash, and extract adapters backed by the Windows built-in tools
//! `curl.exe`, `certutil.exe`, and `tar.exe`. Each runs through the `Runner` port.

use std::path::Path;

use crate::application::ports::{Archive, Downloader, PortError, RunOutput, Runner};

/// `Downloader` that uses `curl.exe` to download and `certutil.exe` to hash.
pub struct CurlDownloader<'a> {
    runner: &'a dyn Runner,
}

impl<'a> CurlDownloader<'a> {
    /// Creates a downloader that runs the Windows tools through `runner`.
    #[must_use]
    pub fn new(runner: &'a dyn Runner) -> Self {
        Self { runner }
    }
}

impl Downloader for CurlDownloader<'_> {
    fn download(&self, url: &str, dest: &Path) -> Result<(), PortError> {
        let dest_text = dest.to_string_lossy().into_owned();
        let output = self.runner.run(
            Path::new("curl.exe"),
            &[
                "-fsSL",
                "--proto",
                "=https",
                "--tlsv1.2",
                "-o",
                dest_text.as_str(),
                url,
            ],
        )?;
        require_success("curl.exe", &output)
    }

    fn sha256(&self, path: &Path) -> Result<String, PortError> {
        let path_text = path.to_string_lossy().into_owned();
        let output = self.runner.run(
            Path::new("certutil.exe"),
            &["-hashfile", path_text.as_str(), "SHA256"],
        )?;
        require_success("certutil.exe", &output)?;
        // certutil prints the digest in space-separated groups; keep only the 64 hex digits.
        output
            .lines
            .iter()
            .map(|line| {
                line.split_whitespace()
                    .collect::<String>()
                    .to_ascii_lowercase()
            })
            .find(|hash| hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .ok_or_else(|| PortError("certutil.exe printed no SHA-256 hash".to_owned()))
    }
}

/// `Archive` that uses `tar.exe` (bsdtar, built into Windows 10 and later).
pub struct TarArchive<'a> {
    runner: &'a dyn Runner,
}

impl<'a> TarArchive<'a> {
    /// Creates an archive adapter that runs `tar.exe` through `runner`.
    #[must_use]
    pub fn new(runner: &'a dyn Runner) -> Self {
        Self { runner }
    }
}

impl Archive for TarArchive<'_> {
    fn extract(&self, zip: &Path, dest: &Path) -> Result<(), PortError> {
        let zip_text = zip.to_string_lossy().into_owned();
        let dest_text = dest.to_string_lossy().into_owned();
        let output = self.runner.run(
            Path::new("tar.exe"),
            &["-xf", zip_text.as_str(), "-C", dest_text.as_str()],
        )?;
        require_success("tar.exe", &output)
    }
}

/// Turns a non-zero exit code into an error that names the tool and its last output line.
fn require_success(tool: &str, output: &RunOutput) -> Result<(), PortError> {
    if output.code == 0 {
        return Ok(());
    }
    let last = output.lines.last().map_or("(no output)", String::as_str);
    Err(PortError(format!("{tool} exited {}: {last}", output.code)))
}
