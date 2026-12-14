//! Tests for the Codex shell doctor. Every test works in its own temporary directory and uses
//! an in-memory PATH store, so no real config, PATH or release is touched.

use super::*;
use std::cell::{Cell, RefCell};
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

/// In-memory user PATH.
struct MemoryPath {
    value: RefCell<Option<String>>,
}

impl MemoryPath {
    fn new(value: Option<&str>) -> Self {
        Self {
            value: RefCell::new(value.map(str::to_owned)),
        }
    }
}

impl VariableStore for MemoryPath {
    fn read(&self) -> Option<String> {
        self.value.borrow().clone()
    }
    fn write(&self, value: &str) -> bool {
        *self.value.borrow_mut() = Some(value.to_owned());
        true
    }
}

/// In-memory user `CODEX_HOME`. An unreadable store fails every read, as when PowerShell
/// cannot run, and counts the writes it receives.
struct MemoryCodexHome {
    value: RefCell<String>,
    readable: bool,
    writes: Cell<usize>,
}

impl MemoryCodexHome {
    /// A readable store; `None` means the variable is unset.
    fn new(value: Option<&str>) -> Self {
        Self {
            value: RefCell::new(value.unwrap_or_default().to_owned()),
            readable: true,
            writes: Cell::new(0),
        }
    }

    fn unreadable(value: &str) -> Self {
        Self {
            value: RefCell::new(value.to_owned()),
            readable: false,
            writes: Cell::new(0),
        }
    }

    fn writes(&self) -> usize {
        self.writes.get()
    }
}

impl VariableStore for MemoryCodexHome {
    fn read(&self) -> Option<String> {
        self.readable.then(|| self.value.borrow().clone())
    }
    fn write(&self, value: &str) -> bool {
        self.writes.set(self.writes.get() + 1);
        *self.value.borrow_mut() = value.to_owned();
        true
    }
}

struct Fixture {
    root: PathBuf,
    paths: Paths,
}

impl Fixture {
    fn new(name: &str) -> io::Result<Self> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let root = std::env::temp_dir().join(format!("oxide-doctor-{name}-{nanos}"));
        let paths = Paths {
            oxide_home: root.join(".oxide"),
            codex_home: root.join(".codex"),
            profile_codex: root.join("profile").join(".codex"),
        };
        fs::create_dir_all(&paths.codex_home)?;
        Ok(Self { root, paths })
    }

    fn release_bin(&self) -> PathBuf {
        self.paths
            .oxide_home
            .join("releases")
            .join("oxide-1")
            .join("bin")
    }

    /// Installs an active release with `bash.exe` and `oxide-codex.exe`, and an install.json.
    fn install_release(&self) -> io::Result<()> {
        let bin = self.release_bin();
        fs::create_dir_all(&bin)?;
        fs::write(bin.join("bash.exe"), b"bash")?;
        fs::write(bin.join(SHIM_SOURCE), b"shim-v2")?;
        fs::write(
            self.paths.oxide_home.join("install.json"),
            r#"{"schema":1,"active":{"id":"oxide-1"}}"#,
        )
    }

    fn write_config(&self, text: &str) -> io::Result<()> {
        fs::write(self.paths.codex_home.join("config.toml"), text)
    }

    fn config_text(&self) -> String {
        fs::read_to_string(self.paths.codex_home.join("config.toml")).unwrap_or_default()
    }

    fn oxide_bin(&self) -> PathBuf {
        self.paths.oxide_home.join("bin")
    }

    fn codex_dir(&self) -> PathBuf {
        self.root.join("npm")
    }

    fn mcp_config(&self) -> String {
        format!(
            "[mcp_servers.oxide]\ncommand = '{}'\nargs = [\"mcp\"]\ntool_timeout_sec = 660\n",
            self.oxide_bin().join(SHELL_BINARY).display()
        )
    }

    fn user_path(&self) -> String {
        format!(
            "{};{}",
            self.oxide_bin().display(),
            self.codex_dir().display()
        )
    }

    fn store(&self) -> MemoryPath {
        MemoryPath::new(Some(&self.user_path()))
    }

    /// User `CODEX_HOME` already set to the profile's `.codex`, so the check is healthy.
    fn codex_store(&self) -> MemoryCodexHome {
        MemoryCodexHome::new(Some(&self.paths.profile_codex.display().to_string()))
    }

    fn make_codex_dir(&self) -> io::Result<()> {
        fs::create_dir_all(self.codex_dir())?;
        fs::write(self.codex_dir().join("codex.cmd"), b"codex")
    }

    /// Creates `~/.oxide/bin/codex.exe` with the content of the installed release shim.
    fn install_shim(&self) -> io::Result<()> {
        fs::create_dir_all(self.oxide_bin())?;
        fs::write(self.oxide_bin().join(SHIM), b"shim-v2")
    }

    fn check<'a>(report: &'a Report, id: &str) -> Result<&'a Check, String> {
        report
            .checks
            .iter()
            .find(|c| c.id == id)
            .ok_or_else(|| format!("check {id} present"))
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).ok();
    }
}

#[test]
fn healthy_install_reports_ok_and_exit_zero() -> TestResult {
    let fx = Fixture::new("healthy")?;
    fx.install_release()?;
    fx.make_codex_dir()?;
    fx.install_shim()?;
    fx.write_config(&fx.mcp_config())?;

    let report = run(&fx.paths, false, &fx.store(), &fx.codex_store());
    assert_eq!(report.overall(), Status::Ok, "{:?}", report.checks);
    assert_eq!(report.exit_code(), 0);
    assert!(
        report.human_line().ends_with("(ok)"),
        "{}",
        report.human_line()
    );
    assert_eq!(report.to_json()["ok"], true);
    Ok(())
}

#[test]
fn missing_mcp_registration_is_drift_without_fix_and_fixed_with_fix() -> TestResult {
    let fx = Fixture::new("mcp")?;
    fx.install_release()?;
    fx.make_codex_dir()?;
    fx.install_shim()?;
    fx.write_config("model = \"gpt\"\n")?;

    let report = run(&fx.paths, false, &fx.store(), &fx.codex_store());
    assert_eq!(
        Fixture::check(&report, "mcp-registration")?.status,
        Status::Drift
    );
    assert_eq!(report.exit_code(), 1);

    let fixed = run(&fx.paths, true, &fx.store(), &fx.codex_store());
    assert_eq!(
        Fixture::check(&fixed, "mcp-registration")?.status,
        Status::Fixed
    );
    let text = fx.config_text();
    assert!(text.contains("model = \"gpt\""), "formatting kept: {text}");
    assert!(text.contains("tool_timeout_sec = 660"), "{text}");
    assert!(
        fx.paths.codex_home.join("config.toml.bak").is_file(),
        "backup written"
    );
    assert_eq!(fixed.exit_code(), 0);
    Ok(())
}

#[test]
fn the_legacy_oxide_bash_mcp_table_is_migrated_to_oxide() -> TestResult {
    let fx = Fixture::new("legacy-mcp")?;
    fx.install_release()?;
    fx.make_codex_dir()?;
    fx.install_shim()?;
    fx.write_config(
        &fx.mcp_config()
            .replace("mcp_servers.oxide]", "mcp_servers.oxide-bash]"),
    )?;

    let report = run(&fx.paths, false, &fx.store(), &fx.codex_store());
    assert_eq!(
        Fixture::check(&report, "mcp-registration")?.status,
        Status::Drift
    );
    let fixed = run(&fx.paths, true, &fx.store(), &fx.codex_store());
    assert_eq!(
        Fixture::check(&fixed, "mcp-registration")?.status,
        Status::Fixed
    );
    let text = fx.config_text();
    assert!(text.contains("[mcp_servers.oxide]"), "{text}");
    assert!(!text.contains("oxide-bash"), "{text}");
    Ok(())
}

#[test]
fn stale_windows_shell_path_is_removed_only_when_non_active() -> TestResult {
    let fx = Fixture::new("stale")?;
    fx.install_release()?;
    fx.make_codex_dir()?;
    fx.install_shim()?;
    let stale = fx
        .paths
        .oxide_home
        .join("releases")
        .join("oxide-0")
        .join("bin")
        .join("bash.exe");
    fx.write_config(&format!(
        "{}\n[windows]\nshell_path = '{}'\n",
        fx.mcp_config(),
        stale.display()
    ))?;

    let report = run(&fx.paths, true, &fx.store(), &fx.codex_store());
    assert_eq!(
        Fixture::check(&report, "stale-shell-path")?.status,
        Status::Fixed
    );
    assert!(
        !fx.config_text().contains("shell_path"),
        "{}",
        fx.config_text()
    );
    assert!(
        !fx.config_text().contains("[windows]"),
        "empty table removed"
    );

    let active = fx.release_bin().join("bash.exe");
    fx.write_config(&format!(
        "{}\n[windows]\nshell_path = '{}'\n",
        fx.mcp_config(),
        active.display()
    ))?;
    let kept = run(&fx.paths, false, &fx.store(), &fx.codex_store());
    assert_eq!(
        Fixture::check(&kept, "stale-shell-path")?.status,
        Status::Ok
    );
    Ok(())
}

#[test]
fn path_order_drift_is_fixed_by_moving_oxide_bin_to_front() -> TestResult {
    let fx = Fixture::new("path")?;
    fx.install_release()?;
    fx.make_codex_dir()?;
    fx.install_shim()?;
    fx.write_config(&fx.mcp_config())?;
    let store = MemoryPath::new(Some(&format!(
        "{};{}",
        fx.codex_dir().display(),
        fx.oxide_bin().display()
    )));

    let report = run(&fx.paths, true, &store, &fx.codex_store());
    assert_eq!(Fixture::check(&report, "path-order")?.status, Status::Fixed);
    let written = store.read().ok_or("written PATH")?;
    assert!(
        written.starts_with(&fx.oxide_bin().display().to_string()),
        "{written}"
    );
    assert_eq!(written.matches("npm").count(), 1);
    Ok(())
}

#[test]
fn shim_is_copied_from_release_when_missing_and_reported_when_not_fixable() -> TestResult {
    let fx = Fixture::new("shim")?;
    fx.install_release()?;
    fx.make_codex_dir()?;
    fx.write_config(&fx.mcp_config())?;

    let dry = run(&fx.paths, false, &fx.store(), &fx.codex_store());
    assert_eq!(Fixture::check(&dry, "codex-shim")?.status, Status::Drift);
    assert!(!fx.oxide_bin().join(SHIM).exists());

    let fixed = run(&fx.paths, true, &fx.store(), &fx.codex_store());
    assert_eq!(Fixture::check(&fixed, "codex-shim")?.status, Status::Fixed);
    assert_eq!(fs::read(fx.oxide_bin().join(SHIM))?, b"shim-v2");
    Ok(())
}

#[test]
fn missing_manifest_reports_no_active_release() -> TestResult {
    let fx = Fixture::new("manifest")?;
    fx.make_codex_dir()?;
    let report = run(&fx.paths, false, &fx.store(), &fx.codex_store());
    assert!(report.bash.is_none());
    assert_eq!(
        Fixture::check(&report, "active-shell")?.status,
        Status::Drift
    );
    assert!(report.human_line().contains("<no active release>"));
    Ok(())
}

#[test]
fn unparseable_config_is_reported_not_overwritten() -> TestResult {
    let fx = Fixture::new("broken")?;
    fx.install_release()?;
    fx.make_codex_dir()?;
    fx.install_shim()?;
    fx.write_config("[mcp_servers\nbroken")?;

    let report = run(&fx.paths, true, &fx.store(), &fx.codex_store());
    assert_eq!(
        Fixture::check(&report, "mcp-registration")?.status,
        Status::Drift
    );
    assert_eq!(fx.config_text(), "[mcp_servers\nbroken");
    Ok(())
}

#[test]
fn expand_resolves_environment_references_and_keeps_unknown_ones() {
    assert_eq!(
        expand("%OXIDE_DOCTOR_UNSET_NAME%\\bin"),
        PathBuf::from("%OXIDE_DOCTOR_UNSET_NAME%\\bin")
    );
    assert_eq!(expand("C:\\plain"), PathBuf::from("C:\\plain"));
}

#[test]
fn unset_user_codex_home_is_drift_and_fixed_to_the_profile_codex_dir() -> TestResult {
    let fx = Fixture::new("codex-home-unset")?;
    fx.install_release()?;
    fx.make_codex_dir()?;
    fx.install_shim()?;
    fx.write_config(&fx.mcp_config())?;
    let codex = MemoryCodexHome::new(None);

    let dry = run(&fx.paths, false, &fx.store(), &codex);
    assert_eq!(Fixture::check(&dry, "codex-home")?.status, Status::Drift);
    assert_eq!(dry.exit_code(), 1);
    assert_eq!(codex.read().as_deref(), Some(""), "no fix means no write");

    let fixed = run(&fx.paths, true, &fx.store(), &codex);
    assert_eq!(Fixture::check(&fixed, "codex-home")?.status, Status::Fixed);
    assert_eq!(
        codex.read(),
        Some(fx.paths.profile_codex.display().to_string()),
        "CODEX_HOME points at %USERPROFILE%\\.codex, not the --codex-home override"
    );
    assert_eq!(fixed.exit_code(), 0);
    Ok(())
}

#[test]
fn user_codex_home_already_set_is_kept_as_written() -> TestResult {
    let fx = Fixture::new("codex-home-kept")?;
    fx.install_release()?;
    fx.make_codex_dir()?;
    fx.install_shim()?;
    fx.write_config(&fx.mcp_config())?;
    let codex = MemoryCodexHome::new(Some(r"D:\elsewhere\codex"));

    let report = run(&fx.paths, true, &fx.store(), &codex);
    assert_eq!(Fixture::check(&report, "codex-home")?.status, Status::Ok);
    assert_eq!(codex.read().as_deref(), Some(r"D:\elsewhere\codex"));
    Ok(())
}

#[test]
fn unreadable_user_codex_home_is_drift_and_never_overwritten_by_fix() -> TestResult {
    let fx = Fixture::new("codex-home-unreadable")?;
    fx.install_release()?;
    fx.make_codex_dir()?;
    fx.install_shim()?;
    fx.write_config(&fx.mcp_config())?;
    let codex = MemoryCodexHome::unreadable(r"D:\kept\codex");

    let report = run(&fx.paths, true, &fx.store(), &codex);
    let check = Fixture::check(&report, "codex-home")?;
    assert_eq!(check.status, Status::Drift, "{}", check.detail);
    assert!(check.detail.contains("cannot read"), "{}", check.detail);
    assert_eq!(codex.writes(), 0, "a failed read must not trigger a write");
    assert_eq!(report.exit_code(), 1);
    Ok(())
}

#[test]
fn with_front_moves_entry_and_drops_later_duplicates() {
    let front = Path::new(r"C:\Users\t\.oxide\bin");
    let out = with_front(r"C:\a;C:\Users\t\.oxide\BIN\;C:\b", front);
    assert_eq!(out, r"C:\Users\t\.oxide\bin;C:\a;C:\b");
}
