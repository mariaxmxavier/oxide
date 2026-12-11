//! Install locations of rtk on Windows.

use std::path::{Path, PathBuf};

/// File locations used by one rtk install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtkLayout {
    /// `<home>\.oxide\bin`, where `rtk.exe` is installed.
    pub bin_dir: PathBuf,
    /// `<home>\.oxide\bin\rtk.exe`.
    pub exe: PathBuf,
    /// `<local app data>\Oxide\rtk\<version>`, the cache for one release.
    pub cache_dir: PathBuf,
    /// Downloaded release zip inside `cache_dir`.
    pub zip: PathBuf,
    /// Extraction directory inside `cache_dir`.
    pub extract_dir: PathBuf,
}

impl RtkLayout {
    /// Builds the layout for one pinned release.
    #[must_use]
    pub fn new(home: &Path, local_app_data: &Path, version: &str, asset: &str) -> Self {
        let bin_dir = home.join(".oxide").join("bin");
        let exe = bin_dir.join("rtk.exe");
        let cache_dir = local_app_data.join("Oxide").join("rtk").join(version);
        let zip = cache_dir.join(asset);
        let extract_dir = cache_dir.join("extract");
        Self {
            bin_dir,
            exe,
            cache_dir,
            zip,
            extract_dir,
        }
    }
}
