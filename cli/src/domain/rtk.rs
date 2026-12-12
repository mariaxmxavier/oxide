//! Immutable, build-pinned RTK release metadata.

use toml_edit::DocumentMut;

/// One native Windows RTK release pinned by `dependencies/rtk/dependency.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtkPin {
    /// Semantic release version.
    pub version: String,
    /// Release ZIP name.
    pub asset: String,
    /// Immutable HTTPS asset URL.
    pub url: String,
    /// Lowercase SHA-256 of the release ZIP.
    pub sha256: String,
    /// Executable file inside the release ZIP.
    pub exe: String,
    /// Lowercase SHA-256 of the executable.
    pub exe_sha256: String,
    /// Lowercase SHA-256 of the Apache license document.
    pub license_sha256: String,
    /// Lowercase SHA-256 of the RTK engine license document.
    pub engine_license_sha256: String,
}

impl RtkPin {
    /// Reads and validates the RTK pin embedded from the repository manifest.
    ///
    /// # Errors
    /// Returns an error when a required field is absent or malformed.
    pub fn embedded() -> Result<Self, String> {
        Self::parse(include_str!("../../../dependencies/rtk/dependency.toml"))
    }

    /// Parses a pin document.
    ///
    /// # Errors
    /// Returns an error when the manifest is malformed, the URL is not HTTPS, the asset
    /// does not match the pinned version, or the digest is malformed.
    pub fn parse(text: &str) -> Result<Self, String> {
        let document = text
            .parse::<DocumentMut>()
            .map_err(|error| format!("RTK pin is invalid TOML: {error}"))?;
        let release = document
            .get("release")
            .and_then(toml_edit::Item::as_table)
            .ok_or_else(|| "RTK pin is missing [release]".to_owned())?;
        let value = |name: &str| -> Result<String, String> {
            release
                .get(name)
                .and_then(toml_edit::Item::as_str)
                .map(str::to_owned)
                .ok_or_else(|| format!("RTK pin is missing [release].{name}"))
        };
        let version = value("version")?;
        let asset = value("asset")?;
        let url = value("url")?;
        let sha256 = value("sha256")?.to_ascii_lowercase();
        let exe = value("exe")?;
        let exe_sha256 = value("exe_sha256")?.to_ascii_lowercase();
        let license_sha256 = value("license_sha256")?.to_ascii_lowercase();
        let engine_license_sha256 = value("engine_license_sha256")?.to_ascii_lowercase();
        if !valid_version(&version) {
            return Err("RTK release version must be numeric dotted form".to_owned());
        }
        if asset != "rtk-x86_64-pc-windows-msvc.zip" {
            return Err(format!("unsupported RTK Windows asset: {asset}"));
        }
        if exe != "rtk.exe" {
            return Err(format!("unsupported RTK executable path: {exe}"));
        }
        if exe_sha256.len() != 64 || !exe_sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("RTK executable SHA-256 must be 64 hexadecimal characters".to_owned());
        }
        for (name, digest) in [
            ("license_sha256", &license_sha256),
            ("engine_license_sha256", &engine_license_sha256),
        ] {
            if digest.len() != 64 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Err(format!("RTK {name} must be 64 hexadecimal characters"));
            }
        }
        if !url.starts_with("https://github.com/rtk-ai/rtk/releases/download/")
            || !url.ends_with(&asset)
            || !url.contains(&format!("/v{version}/"))
        {
            return Err(
                "RTK release URL does not match the pinned Windows version and asset".to_owned(),
            );
        }
        if sha256.len() != 64 || !sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("RTK release SHA-256 must be 64 hexadecimal characters".to_owned());
        }
        Ok(Self {
            version,
            asset,
            url,
            sha256,
            exe,
            exe_sha256,
            license_sha256,
            engine_license_sha256,
        })
    }
}

fn valid_version(version: &str) -> bool {
    !version.is_empty()
        && version
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::RtkPin;

    const PIN: &str = include_str!("../../../dependencies/rtk/dependency.toml");

    #[test]
    fn checked_in_pin_names_a_versioned_windows_asset() -> Result<(), String> {
        let pin = RtkPin::parse(PIN)?;
        assert_eq!(pin.version, "1.3.0");
        assert!(pin.url.contains("/v1.3.0/"));
        assert_eq!(pin.sha256.len(), 64);
        Ok(())
    }

    #[test]
    fn rejects_a_pin_with_an_unmatched_url_or_bad_digest() {
        let bad_url = PIN.replace("/v1.3.0/", "/v1.2.0/");
        assert!(RtkPin::parse(&bad_url).is_err());
        let bad_digest = PIN.replace("sha256 = \"", "sha256 = \"xyz");
        assert!(RtkPin::parse(&bad_digest).is_err());
    }
}
