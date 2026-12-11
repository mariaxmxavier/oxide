//! The pinned rtk release that this build installs.

/// A pinned rtk release, read from `dependencies/rtk/dependency.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtkPin {
    /// Release version, for example `1.3.0`.
    pub version: String,
    /// HTTPS download URL of the release zip.
    pub url: String,
    /// Zip asset file name, for example `rtk-x86_64-pc-windows-msvc.zip`.
    pub asset: String,
    /// Lowercase hex SHA-256 of the release zip.
    pub sha256: String,
    /// Executable path inside the extracted zip, relative to the extraction root.
    pub exe: String,
}
