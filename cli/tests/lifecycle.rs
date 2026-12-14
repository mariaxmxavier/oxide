//! Lifecycle acceptance tests for `oxide install`, `status` and `uninstall`.
//!
//! Every test runs against a temporary root. The child processes, the user environment and the
//! clock are simulated, so no test starts a real shell, reads the real profile or changes a
//! persistent environment variable. Real files are written under the temporary root through the
//! real file system and state adapters, so the atomic publish, the journal and the lock are
//! exercised as they run in production.
//!
//! Fault injection covers verification failure, a failed record write, a failed agent write, a
//! failed environment write (partial activation), and a simulated process crash (a panic that
//! unwinds through the service) at staging and at activation. Each crash is followed by a fresh
//! run that must recover.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use oxide::application::ports::Ports;
use oxide::application::ports::download::{Downloader, ToolError};
use oxide::application::ports::environment::{EnvError, Environment};
use oxide::application::ports::log::{Clock, InstallLog, LogError, LogRecord};
use oxide::application::ports::manifest::{ManifestError, ManifestSource};
use oxide::application::ports::reporter::{Header, Reporter};
use oxide::application::ports::runner::{CommandSpec, RunError, Runner};
use oxide::application::ports::state::{InstallLock, Scratch, StateStore};
use oxide::application::services::install::InstallService;
use oxide::application::steps::record::InstallRecord;
use oxide::domain::env::{
    CLAUDE_CODE_GIT_BASH_PATH, CODEX_HOME, OXIDE_RTK_PATH, OXIDE_TRACE_PATH, PATH,
};
use oxide::domain::options::Options;
use oxide::domain::outcome::{RunSummary, StepOutcome};
use oxide::domain::rtk::RtkPin;
use oxide::domain::step::StepLabel;
use oxide::infrastructure::log::JsonlInstallLog;
use oxide::infrastructure::platform::windows::filesystem::StdFileSystem;
use oxide::infrastructure::state::JsonStateStore;
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

/// Hook command the Claude `PreToolUse` registration uses.
const HOOK: &str = "~/.oxide/bin/oxide-shell.exe hook claude-pre-tool-use";

/// SHA-256 name of the one license text the fixture notice table links to.
fn license_digest() -> String {
    "ab".repeat(32)
}

/// Notice table of the fixture build, in the generator's format: one link per license text.
fn notice_table() -> String {
    format!(
        "| `fixture` | `0.1.0` | `MIT` | canonical SPDX | `licenses/{}.txt` | `MIT.txt` |\n",
        license_digest()
    )
}

/// Launch behaviour of a simulated agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AgentMode {
    /// Not installed: `oxide-shell configure` reports `agent-absent`.
    Absent,
    /// Installed but stock: it cannot select a shell, so it reports `unsupported`.
    Stock,
    /// Installed and able to select Oxide's shell.
    Supported,
}

/// Simulated user machine and external programs.
struct World {
    repo: PathBuf,
    process_env: BTreeMap<String, String>,
    user_env: RefCell<BTreeMap<String, String>>,
    messages: RefCell<Vec<String>>,
    tick: AtomicU64,
    claude: Cell<AgentMode>,
    codex: Cell<AgentMode>,
    cargo_exit: Cell<i32>,
    verify_exit: Cell<i32>,
    crash_on_verify: Cell<bool>,
    fail_env_set: RefCell<Option<String>>,
    crash_env_set: RefCell<Option<String>>,
    fail_published_verify: Cell<bool>,
    edit_during_staging: RefCell<Option<PathBuf>>,
    rtk_downloads: Cell<usize>,
    fail_rtk_checksum: Cell<bool>,
    rtk_telemetry: Cell<bool>,
    rtk_codex_hook: Cell<bool>,
    /// Makes the simulated RTK write its Codex hook as RTK 1.3.0 does: a plain `rtk hook codex`
    /// entry, even when Oxide's entry is already present.
    rtk_plain_codex_hook: Cell<bool>,
    interactive: Cell<bool>,
}

impl World {
    fn new(repo: PathBuf, home: &Path, local_app_data: &Path) -> Self {
        let process_env = BTreeMap::from([
            ("USERPROFILE".to_owned(), home.display().to_string()),
            (
                "LOCALAPPDATA".to_owned(),
                local_app_data.display().to_string(),
            ),
        ]);
        Self {
            repo,
            process_env,
            user_env: RefCell::new(BTreeMap::from([(
                PATH.to_owned(),
                r"C:\tools;C:\Windows".to_owned(),
            )])),
            messages: RefCell::new(Vec::new()),
            tick: AtomicU64::new(0),
            claude: Cell::new(AgentMode::Absent),
            codex: Cell::new(AgentMode::Absent),
            cargo_exit: Cell::new(0),
            verify_exit: Cell::new(0),
            crash_on_verify: Cell::new(false),
            fail_env_set: RefCell::new(None),
            crash_env_set: RefCell::new(None),
            fail_published_verify: Cell::new(false),
            edit_during_staging: RefCell::new(None),
            rtk_downloads: Cell::new(0),
            fail_rtk_checksum: Cell::new(false),
            rtk_telemetry: Cell::new(false),
            rtk_codex_hook: Cell::new(false),
            rtk_plain_codex_hook: Cell::new(false),
            interactive: Cell::new(true),
        }
    }

    /// Simulates the pinned RTK's global setup: `init -g` writes the Claude guide and adds
    /// RTK's own Claude hook to `settings.json`, and `telemetry` enables and reports telemetry.
    fn fake_rtk(&self, spec: &CommandSpec, on_line: &mut dyn FnMut(&str)) -> Result<i32, RunError> {
        let args: Vec<&str> = spec.args.iter().map(String::as_str).collect();
        let home = PathBuf::from(
            self.process_env
                .get("USERPROFILE")
                .cloned()
                .unwrap_or_default(),
        );
        let claude = home.join(".claude");
        let failed = |error: io::Error| RunError::Spawn {
            program: spec.program.clone(),
            reason: error.to_string(),
        };
        match args.as_slice() {
            _ if args.contains(&"--codex") && args.contains(&"--auto-patch") => {
                // The real rtk 1.3.0 rejects this combination, so the fake must too.
                on_line("rtk: --codex cannot be combined with --auto-patch");
                return Ok(2);
            }
            ["telemetry", "enable"] if !spec.inherit_stdio => {
                on_line(
                    "consent requires interactive terminal — cannot enable telemetry in piped mode",
                );
                return Ok(1);
            }
            ["telemetry", "enable"] => self.rtk_telemetry.set(true),
            ["telemetry", "status"] => on_line(if self.rtk_telemetry.get() {
                "enabled: yes"
            } else {
                "enabled: no"
            }),
            ["init", "-g", "--uninstall"] => {
                let _removed = fs::remove_file(claude.join("RTK.md"));
            }
            ["init", "-g", "--auto-patch", "--no-trust-filters"] => {
                fs::create_dir_all(&claude).map_err(failed)?;
                fs::write(claude.join("RTK.md"), "rtk guide").map_err(failed)?;
                add_rtk_claude_hook(&claude.join("settings.json")).map_err(failed)?;
            }
            ["init", "-g", "--codex", "--no-trust-filters"] => {
                fs::create_dir_all(home.join(".codex")).map_err(failed)?;
                fs::write(home.join(".codex").join("RTK.md"), "rtk codex guide").map_err(failed)?;
                if self.rtk_plain_codex_hook.get() {
                    add_plain_rtk_codex_hook(&home.join(".codex").join("hooks.json"))
                        .map_err(failed)?;
                } else if self.rtk_codex_hook.get() {
                    add_rtk_codex_hook(&home.join(".codex").join("hooks.json")).map_err(failed)?;
                }
            }
            _ => {}
        }
        Ok(0)
    }

    /// Answers `oxide-shell configure <agent>` for the simulated agent, writing the configured
    /// file only in a non-dry run, as the real helper does.
    fn configure(&self, args: &[String], env: &[(String, String)]) -> String {
        let agent = args.get(1).map_or("", String::as_str);
        let mode = if agent == "claude" {
            self.claude.get()
        } else {
            self.codex.get()
        };
        match mode {
            AgentMode::Absent => {
                r#"{"ok":true,"status":"agent-absent","changed":false,"applied":false}"#.to_owned()
            }
            AgentMode::Stock => {
                r#"{"ok":true,"status":"unsupported","changed":false,"applied":false}"#.to_owned()
            }
            AgentMode::Supported => {
                let bash = value_after(args, "--shell").unwrap_or_default();
                let dry = args.iter().any(|arg| arg == "--dry-run");
                let target = if agent == "claude" {
                    let home = env
                        .iter()
                        .find(|(name, _)| name == "USERPROFILE")
                        .map_or_else(String::new, |(_, value)| value.clone());
                    PathBuf::from(home).join(".claude").join("settings.json")
                } else {
                    PathBuf::from(value_after(args, "--codex-home").unwrap_or_default())
                        .join("config.toml")
                };
                let current = fs::read_to_string(&target).ok();
                let merged = if agent == "claude" {
                    merge_claude(current.as_deref())
                } else {
                    merge_codex(current.as_deref(), &bash)
                };
                let changed = current.as_deref() != Some(merged.as_str());
                if changed && !dry {
                    if let Some(parent) = target.parent() {
                        fs::create_dir_all(parent).ok();
                    }
                    fs::write(&target, &merged).ok();
                }
                let status = if changed { "configured" } else { "unchanged" };
                let applied = changed && !dry;
                format!(
                    r#"{{"ok":true,"status":"{status}","changed":{changed},"applied":{applied}}}"#
                )
            }
        }
    }
}

/// Claude settings with the Oxide `PreToolUse` hook registered.
fn merge_claude(current: Option<&str>) -> String {
    let mut doc: serde_json::Value = current
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    let hook = serde_json::json!({"type": "command", "command": HOOK});
    let registered = doc
        .pointer("/hooks/PreToolUse")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|groups| {
            groups.iter().any(|group| {
                group["hooks"]
                    .as_array()
                    .is_some_and(|hooks| hooks.contains(&hook))
            })
        });
    if !registered {
        let group = serde_json::json!({"matcher": "Bash", "hooks": [hook]});
        let hooks = doc.as_object_mut().map(|object| {
            object
                .entry("hooks")
                .or_insert_with(|| serde_json::json!({}))
        });
        if let Some(hooks) = hooks.and_then(serde_json::Value::as_object_mut) {
            let groups = hooks
                .entry("PreToolUse")
                .or_insert_with(|| serde_json::json!([]));
            if let Some(groups) = groups.as_array_mut() {
                groups.push(group);
            }
        }
    }
    let mut text = serde_json::to_string_pretty(&doc).unwrap_or_default();
    text.push('\n');
    text
}

/// Codex config with `[windows] shell_path` set to `bash`.
fn merge_codex(current: Option<&str>, bash: &str) -> String {
    let mut doc: toml_edit::DocumentMut = current.unwrap_or_default().parse().unwrap_or_default();
    doc["windows"]["shell_path"] = toml_edit::value(bash);
    doc.to_string()
}

/// The argument that follows `flag`, if present.
fn value_after(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|arg| arg == flag)
        .and_then(|index| args.get(index + 1))
        .cloned()
}

/// Deterministic 256-bit stand-in for SHA-256, sufficient to detect any byte change.
fn digest(bytes: &[u8]) -> String {
    let mut out = String::new();
    for seed in 0_u64..4 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64 ^ seed;
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        let _ = write!(out, "{hash:016x}");
    }
    out
}

impl Runner for World {
    fn run(&self, spec: &CommandSpec, on_line: &mut dyn FnMut(&str)) -> Result<i32, RunError> {
        if spec.program == "cargo" {
            return Ok(self.cargo_exit.get());
        }
        if spec.program == "curl.exe" {
            self.rtk_downloads.set(self.rtk_downloads.get() + 1);
            let output = spec
                .args
                .windows(2)
                .find(|pair| pair[0] == "--output")
                .map(|pair| PathBuf::from(&pair[1]))
                .ok_or_else(|| RunError::Spawn {
                    program: spec.program.clone(),
                    reason: "missing output path".to_owned(),
                })?;
            fs::write(output, b"fixture rtk archive").map_err(|error| RunError::Spawn {
                program: spec.program.clone(),
                reason: error.to_string(),
            })?;
            return Ok(0);
        }
        if spec.program == "tar.exe" {
            let destination = spec
                .args
                .windows(2)
                .find(|pair| pair[0] == "-C")
                .map(|pair| PathBuf::from(&pair[1]))
                .ok_or_else(|| RunError::Spawn {
                    program: spec.program.clone(),
                    reason: "missing extraction path".to_owned(),
                })?;
            fs::write(destination.join("rtk.exe"), b"fixture rtk exe").map_err(|error| {
                RunError::Spawn {
                    program: spec.program.clone(),
                    reason: error.to_string(),
                }
            })?;
            for license in ["LICENSE", "LICENSE-ENGINE"] {
                fs::write(destination.join(license), format!("{license} fixture")).map_err(
                    |error| RunError::Spawn {
                        program: spec.program.clone(),
                        reason: error.to_string(),
                    },
                )?;
            }
            return Ok(0);
        }
        if spec.program.ends_with("rtk.exe")
            && spec.args.first().is_some_and(|arg| arg == "--version")
        {
            on_line("rtk 1.3.0");
            return Ok(0);
        }
        if spec.program.ends_with("rtk.exe") {
            return self.fake_rtk(spec, on_line);
        }
        if !spec.program.ends_with("oxide-shell.exe") {
            return Ok(0);
        }
        match spec.args.first().map(String::as_str) {
            Some("verify") => {
                if self.crash_on_verify.get() {
                    panic::resume_unwind(Box::new("simulated crash during verification"));
                }
                if self.fail_published_verify.get()
                    && self.user_env.borrow().contains_key(OXIDE_TRACE_PATH)
                {
                    return Ok(1);
                }
                Ok(self.verify_exit.get())
            }
            Some("doctor") => {
                // The fake Codex doctor reports a healthy wiring that needs no repair.
                on_line(
                    r#"{"ok":true,"status":"ok","codex_shell":null,"checks":[],"line":"oxide: codex shell -> fake (ok)"}"#,
                );
                Ok(0)
            }
            Some("configure") => {
                on_line(&self.configure(&spec.args, &spec.env));
                if !spec.args.iter().any(|arg| arg == "--dry-run")
                    && let Some(path) = self.edit_during_staging.borrow().as_ref()
                {
                    fs::write(path, "model = \"edited\"\n").ok();
                }
                Ok(0)
            }
            _ => Ok(2),
        }
    }
}

impl Clock for World {
    fn now_rfc3339_millis(&self) -> String {
        let tick = self.tick.fetch_add(1, Ordering::SeqCst) % 86_400;
        format!(
            "2026-12-12T{:02}:{:02}:{:02}.000Z",
            tick / 3600,
            tick / 60 % 60,
            tick % 60
        )
    }
}

impl Environment for World {
    fn process_var(&self, name: &str) -> Option<String> {
        self.process_env.get(name).cloned()
    }

    fn get_user(&self, name: &str) -> Result<Option<String>, EnvError> {
        Ok(self.user_env.borrow().get(name).cloned())
    }

    fn interactive_terminal(&self) -> bool {
        self.interactive.get()
    }

    fn set_user(&self, name: &str, value: Option<&str>) -> Result<(), EnvError> {
        let crash = self.crash_env_set.borrow().clone();
        if crash.as_deref() == Some(name) {
            panic::resume_unwind(Box::new("simulated crash during activation"));
        }
        let fail = self.fail_env_set.borrow().clone();
        if fail.as_deref() == Some(name) {
            return Err(EnvError {
                action: "write",
                name: name.to_owned(),
                reason: "injected failure".to_owned(),
            });
        }
        let mut user = self.user_env.borrow_mut();
        match value {
            Some(value) => user.insert(name.to_owned(), value.to_owned()),
            None => user.remove(name),
        };
        Ok(())
    }
}

impl Downloader for World {
    fn sha256(&self, path: &Path) -> Result<String, ToolError> {
        if path
            .file_name()
            .is_some_and(|name| name == "rtk-x86_64-pc-windows-msvc.zip")
        {
            let pin = RtkPin::embedded().map_err(|reason| ToolError {
                tool: "certutil.exe",
                reason,
            })?;
            return Ok(if self.fail_rtk_checksum.get() {
                "00".repeat(32)
            } else {
                pin.sha256
            });
        }
        if path.file_name().is_some_and(|name| name == "rtk.exe") {
            let pin = RtkPin::embedded().map_err(|reason| ToolError {
                tool: "certutil.exe",
                reason,
            })?;
            return Ok(pin.exe_sha256);
        }
        if path
            .file_name()
            .is_some_and(|name| name == "LICENSE" || name == "LICENSE-ENGINE")
        {
            let pin = RtkPin::embedded().map_err(|reason| ToolError {
                tool: "certutil.exe",
                reason,
            })?;
            return Ok(if path.file_name().is_some_and(|name| name == "LICENSE") {
                pin.license_sha256
            } else {
                pin.engine_license_sha256
            });
        }
        let bytes = fs::read(path).map_err(|error| ToolError {
            tool: "certutil.exe",
            reason: error.to_string(),
        })?;
        Ok(digest(&bytes))
    }
}

impl Reporter for World {
    fn header(&self, header: &Header) {
        self.messages
            .borrow_mut()
            .push(format!("header {}", header.title));
    }

    fn step_started(&self, _label: &StepLabel) {}

    fn child_line(&self, line: &str) {
        self.messages.borrow_mut().push(line.to_owned());
    }

    fn step_finished(&self, label: &StepLabel, outcome: &StepOutcome) {
        self.messages
            .borrow_mut()
            .push(format!("{} {}", label.id.id(), outcome.kind()));
    }

    fn summary(&self, _summary: &RunSummary) {}

    fn message(&self, text: &str) {
        self.messages.borrow_mut().push(text.to_owned());
    }
}

impl ManifestSource for World {
    fn repo_root(&self) -> Result<PathBuf, ManifestError> {
        Ok(self.repo.clone())
    }
}

impl InstallLog for World {
    fn append(&self, record: &LogRecord) -> Result<(), LogError> {
        JsonlInstallLog::new(self).append(record)
    }
}

/// State adapter that can refuse writes to paths ending in a chosen suffix.
struct FaultyState {
    inner: JsonStateStore,
    fail_writes: RefCell<Option<String>>,
}

impl FaultyState {
    fn gate(&self, path: &Path) -> io::Result<()> {
        let blocked = self.fail_writes.borrow().clone();
        match blocked {
            Some(suffix) if path.to_string_lossy().ends_with(&suffix) => Err(io::Error::other(
                format!("injected write failure for {suffix}"),
            )),
            _ => Ok(()),
        }
    }
}

impl StateStore for FaultyState {
    fn check_path(&self, root: &Path, path: &Path) -> io::Result<()> {
        self.inner.check_path(root, path)
    }

    fn lock(&self, root: &Path) -> io::Result<Box<dyn InstallLock>> {
        self.inner.lock(root)
    }

    fn scratch(&self) -> io::Result<Box<dyn Scratch>> {
        self.inner.scratch()
    }

    fn read(&self, path: &Path) -> io::Result<Option<String>> {
        self.inner.read(path)
    }

    fn write(&self, path: &Path, content: &str) -> io::Result<()> {
        self.gate(path)?;
        self.inner.write(path, content)
    }

    fn copy(&self, from: &Path, to: &Path, replace: bool) -> io::Result<()> {
        self.gate(to)?;
        self.inner.copy(from, to, replace)
    }

    fn prune(&self, path: &Path) -> io::Result<()> {
        self.inner.prune(path)
    }

    fn create_dir(&self, path: &Path) -> io::Result<()> {
        self.inner.create_dir(path)
    }

    fn publish_dir(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.inner.publish_dir(from, to)
    }
}

/// One temporary machine: home, local app data, a repository checkout and the simulated world.
struct Rig {
    _root: TempDir,
    home: PathBuf,
    local_app_data: PathBuf,
    world: World,
    state: FaultyState,
}

const FS: StdFileSystem = StdFileSystem;

impl Rig {
    fn new() -> Result<Self, Box<dyn Error>> {
        let root = TempDir::new()?;
        let home = root.path().join("home");
        let local_app_data = root.path().join("lad");
        let repo = root.path().join("repo");
        fs::create_dir_all(&home)?;
        fs::create_dir_all(&local_app_data)?;
        let rig = Self {
            world: World::new(repo.clone(), &home, &local_app_data),
            state: FaultyState {
                inner: JsonStateStore,
                fail_writes: RefCell::new(None),
            },
            home,
            local_app_data,
            _root: root,
        };
        rig.write_build("v1")?;
        Ok(rig)
    }

    /// Writes a fresh build output; a different `marker` yields a different release.
    fn write_build(&self, marker: &str) -> Result<(), Box<dyn Error>> {
        let repo = &self.world.repo;
        let release = repo.join("target").join("release");
        fs::create_dir_all(&release)?;
        for name in [
            "bash.exe",
            "sh.exe",
            "oxide-brush-engine.exe",
            "oxide-shell.exe",
            "oxide-codex.exe",
        ] {
            fs::write(release.join(name), format!("{name} {marker}"))?;
        }
        fs::write(repo.join("LICENSE"), "license")?;
        fs::write(repo.join("Cargo.lock"), "lock")?;
        let notices = repo.join("docs").join("verification").join("notices");
        fs::create_dir_all(notices.join("licenses"))?;
        fs::write(notices.join("THIRD_PARTY_NOTICES.md"), notice_table())?;
        fs::write(
            notices
                .join("licenses")
                .join(format!("{}.txt", license_digest())),
            "license",
        )?;
        Ok(())
    }

    fn service(&self) -> InstallService<'_> {
        InstallService::new(Ports {
            runner: &self.world,
            fs: &FS,
            env: &self.world,
            downloader: &self.world,
            reporter: &self.world,
            log: &self.world,
            clock: &self.world,
            manifests: &self.world,
            state: &self.state,
            running_exe: None,
        })
    }

    fn install(&self, options: &Options) -> RunSummary {
        self.service().install(options)
    }

    fn uninstall(&self, options: &Options) -> RunSummary {
        self.service().uninstall(options)
    }

    fn status(&self, options: &Options) -> RunSummary {
        self.service().status(options)
    }

    /// Options that keep the user environment untouched and use the temporary roots.
    fn overrides(&self) -> Options {
        Options {
            home: Some(self.home.clone()),
            local_app_data: Some(self.local_app_data.clone()),
            ..Options::default()
        }
    }

    fn record(&self) -> Result<Option<InstallRecord>, Box<dyn Error>> {
        match fs::read_to_string(self.home.join(".oxide").join("install.json")) {
            Ok(text) => Ok(Some(InstallRecord::parse(&text)?)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn release_dir(&self, id: &str) -> PathBuf {
        self.home.join(".oxide").join("releases").join(id)
    }

    fn bash_for(&self, id: &str) -> String {
        self.release_dir(id)
            .join("bin")
            .join("bash.exe")
            .display()
            .to_string()
    }

    /// The stable Oxide-named shell path agents are configured with.
    fn stable_bash(&self) -> String {
        self.home
            .join(".oxide")
            .join("oxide")
            .join("bash.exe")
            .display()
            .to_string()
    }

    fn env(&self) -> BTreeMap<String, String> {
        self.world.user_env.borrow().clone()
    }

    fn journal_exists(&self) -> bool {
        self.home
            .join(".oxide")
            .join("install-transaction.json")
            .exists()
    }

    fn settings(&self) -> PathBuf {
        self.home.join(".claude").join("settings.json")
    }

    fn codex_config(&self) -> PathBuf {
        self.home.join(".codex").join("config.toml")
    }

    fn pending_file(&self) -> PathBuf {
        self.home.join(".oxide").join("pending-releases.json")
    }

    fn installation_log(&self) -> PathBuf {
        self.home
            .join(".oxide")
            .join("logs")
            .join("oxide")
            .join("installation.jsonl")
    }
}

/// Every regular file under `root` with its bytes; empty when `root` does not exist.
fn tree(root: &Path) -> Result<BTreeMap<PathBuf, Vec<u8>>, Box<dyn Error>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                files.insert(path.clone(), fs::read(&path)?);
            }
        }
    }
    Ok(files)
}

/// The profile tree without the historical logs, which every non-dry run appends to, and the
/// lock file, which a mutating run creates once and keeps.
fn without_logs(files: BTreeMap<PathBuf, Vec<u8>>) -> BTreeMap<PathBuf, Vec<u8>> {
    files
        .into_iter()
        .filter(|(path, _)| {
            !path.components().any(|part| part.as_os_str() == "logs")
                && path.file_name().is_none_or(|name| name != "install.lock")
        })
        .collect()
}

/// Settings the user wrote before Oxide ran: a model choice and one unrelated hook.
const USER_SETTINGS: &str = r#"{"model":"keep","hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"C:/tools/user.exe"}]}]}}"#;

/// A Codex hooks file with one user hook and one retired `oxide-rtk.exe` hook.
const CODEX_HOOKS: &str = r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"C:/tools/user.exe"}]},{"matcher":"Bash","hooks":[{"type":"command","command":"C:/Users/a/.oxide/bin/oxide-rtk.exe hook codex"}]}]}}"#;

/// The unrelated hook group that both fixtures above register.
fn user_hook_group() -> serde_json::Value {
    serde_json::json!({"matcher": "Bash", "hooks": [{"type": "command", "command": "C:/tools/user.exe"}]})
}

impl Rig {
    /// The unrelated `rtk.exe` an independent tool keeps under `~/.oxide/bin`.
    fn tool_path(&self) -> PathBuf {
        self.home.join(".oxide").join("bin").join("rtk.exe")
    }

    /// The user backup folder that Oxide writes configuration backups into.
    fn backups_dir(&self) -> PathBuf {
        self.local_app_data.join("Oxide").join("backups")
    }

    /// The Codex hooks file of the default Codex home.
    fn codex_hooks(&self) -> PathBuf {
        self.home.join(".codex").join("hooks.json")
    }
}

/// Checks that the Claude settings still hold the user's model and hook group.
fn ensure_user_claude_settings(rig: &Rig) -> TestResult {
    let doc: serde_json::Value = serde_json::from_str(&fs::read_to_string(rig.settings())?)?;
    ensure(doc["model"] == "keep", "the user's model setting was lost")?;
    let groups = doc
        .pointer("/hooks/PreToolUse")
        .and_then(serde_json::Value::as_array)
        .ok_or("the user's PreToolUse hooks were lost")?;
    ensure(
        groups.contains(&user_hook_group()),
        "the user's hook group was lost",
    )
}

/// Checks that the Codex hooks file holds exactly the user's hook and no retired hook.
fn ensure_user_codex_hooks(rig: &Rig) -> TestResult {
    let text = fs::read_to_string(rig.codex_hooks())?;
    let doc: serde_json::Value = serde_json::from_str(&text)?;
    ensure(
        doc.pointer("/hooks/PreToolUse") == Some(&serde_json::json!([user_hook_group()])),
        format!("the Codex hooks changed unexpectedly: {text}"),
    )?;
    ensure(!text.contains("oxide-rtk"), "the retired RTK hook survived")
}

/// Bytes that no Oxide run may change: an unrelated tool, a historical log and a user backup.
struct Bystanders {
    tool: Vec<u8>,
    log: Vec<u8>,
    backups: BTreeMap<PathBuf, Vec<u8>>,
}

impl Bystanders {
    /// Plants the three bystanders in `rig` and captures their bytes.
    fn plant(rig: &Rig) -> Result<Self, Box<dyn Error>> {
        let tool = rig.tool_path();
        fs::create_dir_all(tool.parent().ok_or("no parent")?)?;
        fs::write(&tool, "independent rtk")?;
        let log = rig.installation_log();
        fs::create_dir_all(log.parent().ok_or("no parent")?)?;
        fs::write(&log, "{\"historical\":true}\n")?;
        let backups = rig.backups_dir();
        fs::create_dir_all(&backups)?;
        fs::write(backups.join("user.bak"), "user backup")?;
        Ok(Self {
            tool: fs::read(&tool)?,
            log: fs::read(&log)?,
            backups: tree(&backups)?,
        })
    }

    /// Checks the bystanders are unchanged. The log may only grow, since every run appends to it.
    fn ensure_intact(&self, rig: &Rig) -> TestResult {
        ensure(
            fs::read(rig.tool_path())? == self.tool,
            "an unrelated tool changed",
        )?;
        ensure(
            fs::read(rig.installation_log())?.starts_with(&self.log),
            "a historical log line was altered",
        )?;
        for (path, bytes) in &self.backups {
            ensure(
                fs::read(path)? == *bytes,
                format!("the user backup {} changed", path.display()),
            )?;
        }
        Ok(())
    }
}

fn ensure(condition: bool, message: impl Into<String>) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(message.into().into())
    }
}

fn ensure_no_failure(summary: &RunSummary) -> TestResult {
    ensure(
        summary.failed == 0,
        format!("run failed: {:?}", summary.failure),
    )
}

fn ensure_failed_at(summary: &RunSummary, step: &str) -> TestResult {
    match &summary.failure {
        Some((label, _)) if label.id.id() == step => Ok(()),
        other => Err(format!("expected a failure at {step}, got {other:?}").into()),
    }
}

/// Runs `action`, treating a simulated crash (an unwinding panic) as the expected outcome.
fn crashes<T>(action: impl FnOnce() -> T) -> TestResult {
    let result = panic::catch_unwind(AssertUnwindSafe(action));
    ensure(result.is_err(), "the simulated crash did not occur")
}

#[test]
fn fresh_install_activates_a_verified_release_and_a_repeat_is_a_no_op() -> TestResult {
    let rig = Rig::new()?;
    let options = Options::default();
    ensure_no_failure(&rig.install(&options))?;

    let record = rig.record()?.ok_or("no install record")?;
    ensure(
        rig.release_dir(&record.active.id)
            .join("bin")
            .join("bash.exe")
            .is_file(),
        "bash.exe was not published",
    )?;
    let env = rig.env();
    ensure(
        env.get(CLAUDE_CODE_GIT_BASH_PATH) == Some(&rig.stable_bash()),
        "CLAUDE_CODE_GIT_BASH_PATH does not name the active bash",
    )?;
    ensure(
        env.contains_key(OXIDE_TRACE_PATH),
        "OXIDE_TRACE_PATH was not set",
    )?;
    ensure(
        env.get(PATH).is_some_and(|path| {
            path.starts_with(&format!(
                "{}\\.oxide\\bin;{}\\bin;",
                rig.home.display(),
                rig.release_dir(&record.active.id).display()
            ))
        }),
        "the hook directory and the active release are not first on Path",
    )?;
    let rtk_dir = rig
        .local_app_data
        .join("Oxide")
        .join("rtk")
        .join(RtkPin::embedded().map_err(io::Error::other)?.version)
        .display()
        .to_string();
    ensure(
        env.get(PATH).is_some_and(|path| {
            path.split(';')
                .any(|entry| entry.eq_ignore_ascii_case(&rtk_dir))
        }),
        "the pinned RTK release directory is not on Path",
    )?;
    ensure(
        !rig.journal_exists(),
        "the journal survived a committed install",
    )?;

    let before = without_logs(tree(&rig.home.join(".oxide"))?);
    let repeat = rig.install(&options);
    ensure_no_failure(&repeat)?;
    ensure(
        repeat.ok == 0,
        format!(
            "a repeat changed {} step(s): {:?}",
            repeat.ok,
            rig.world.messages.borrow()
        ),
    )?;
    ensure(
        without_logs(tree(&rig.home.join(".oxide"))?) == before,
        "a repeated install changed the installation tree",
    )
}

#[test]
fn install_sets_user_codex_home_to_the_profile_codex_dir_when_unset() -> TestResult {
    let rig = Rig::new()?;
    ensure_no_failure(&rig.install(&Options::default()))?;

    let expected = rig.home.join(".codex").display().to_string();
    ensure(
        rig.env().get(CODEX_HOME) == Some(&expected),
        "CODEX_HOME was not set to %USERPROFILE%\\.codex",
    )
}

#[test]
fn install_treats_an_empty_user_codex_home_as_unset() -> TestResult {
    let rig = Rig::new()?;
    rig.world
        .user_env
        .borrow_mut()
        .insert(CODEX_HOME.to_owned(), String::new());
    ensure_no_failure(&rig.install(&Options::default()))?;

    let expected = rig.home.join(".codex").display().to_string();
    ensure(
        rig.env().get(CODEX_HOME) == Some(&expected),
        "an empty CODEX_HOME was not replaced by %USERPROFILE%\\.codex",
    )
}

#[test]
fn install_keeps_a_user_codex_home_that_is_already_set() -> TestResult {
    let rig = Rig::new()?;
    let chosen = r"D:\elsewhere\codex".to_owned();
    rig.world
        .user_env
        .borrow_mut()
        .insert(CODEX_HOME.to_owned(), chosen.clone());
    ensure_no_failure(&rig.install(&Options::default()))?;

    ensure(
        rig.env().get(CODEX_HOME) == Some(&chosen),
        "a user CODEX_HOME that was already set was overwritten",
    )
}

#[test]
fn overrides_do_not_set_the_user_codex_home() -> TestResult {
    let rig = Rig::new()?;
    let options = Options {
        home: Some(rig.home.join("scratch-profile")),
        ..Options::default()
    };
    ensure_no_failure(&rig.install(&options))?;

    ensure(
        !rig.env().contains_key(CODEX_HOME),
        "--home wrote the user CODEX_HOME",
    )
}

#[test]
fn the_configured_shell_is_a_stable_oxide_path_that_survives_a_reinstall() -> TestResult {
    let rig = Rig::new()?;
    let options = Options::default();
    ensure_no_failure(&rig.install(&options))?;
    let first = rig.record()?.ok_or("no record")?.active.id;

    let configured = rig
        .env()
        .get(CLAUDE_CODE_GIT_BASH_PATH)
        .cloned()
        .ok_or("no shell path configured")?;
    let lower = configured.to_ascii_lowercase();
    ensure(
        lower.ends_with("\\oxide\\bash.exe") && !lower.contains("\\releases\\"),
        format!("the shell path is not the stable Oxide path: {configured}"),
    )?;
    let stable = rig.home.join(".oxide").join("oxide");
    for name in ["bash.exe", "sh.exe", "oxide-brush-engine.exe"] {
        ensure(
            stable.join(name).is_file(),
            format!("{name} is not published"),
        )?;
    }

    rig.write_build("v2")?;
    ensure_no_failure(&rig.install(&options))?;
    let second = rig.record()?.ok_or("no record")?.active.id;
    ensure(first != second, "the reinstall did not switch release")?;
    ensure(
        rig.env().get(CLAUDE_CODE_GIT_BASH_PATH) == Some(&configured),
        "the configured shell path changed on reinstall",
    )?;
    ensure(
        Path::new(&configured).is_file(),
        "the configured shell path vanished after a reinstall",
    )?;
    ensure(
        fs::read(&configured)? == fs::read(rig.release_dir(&second).join("bin").join("bash.exe"))?,
        "the stable shell does not match the active release",
    )?;

    ensure_no_failure(&rig.uninstall(&options))?;
    ensure(!stable.exists(), "uninstall left the stable shell in place")
}

#[test]
fn a_session_started_on_a_versioned_shell_keeps_its_release_for_one_more_install() -> TestResult {
    let rig = Rig::new()?;
    let options = Options::default();
    ensure_no_failure(&rig.install(&options))?;
    let first = rig.record()?.ok_or("no record")?.active.id;
    rig.world
        .user_env
        .borrow_mut()
        .insert(CLAUDE_CODE_GIT_BASH_PATH.to_owned(), rig.bash_for(&first));

    rig.write_build("v2")?;
    ensure_no_failure(&rig.install(&options))?;
    ensure(
        Path::new(&rig.bash_for(&first)).is_file(),
        "the release a live session names was deleted in the install that switched the path",
    )?;

    rig.write_build("v3")?;
    ensure_no_failure(&rig.install(&options))?;
    ensure(
        !rig.release_dir(&first).exists(),
        "the held release was never removed",
    )
}

#[test]
fn codex_shim_follows_the_active_release_and_uninstall_removes_it() -> TestResult {
    let rig = Rig::new()?;
    let options = Options::default();
    ensure_no_failure(&rig.install(&options))?;

    let record = rig.record()?.ok_or("no install record")?;
    let shim = rig.home.join(".oxide").join("bin").join("codex.exe");
    let published = fs::read(&shim)?;
    let release_shim = fs::read(
        rig.release_dir(&record.active.id)
            .join("bin")
            .join("oxide-codex.exe"),
    )?;
    ensure(
        published == release_shim,
        "the PATH shim does not match the active release",
    )?;

    ensure_no_failure(&rig.uninstall(&options))?;
    ensure(!shim.exists(), "uninstall left the PATH shim in place")
}

/// Appends RTK's Claude `PreToolUse` hook to an existing settings file. RTK does not create
/// settings for a Claude Code that is absent, so a missing file is left missing.
/// Adds the Codex hook entry as `rtk init -g --codex` writes it: bash syntax in `command` and a
/// cmd.exe batch line in `commandWindows`, which PowerShell 7 cannot parse.
fn add_rtk_codex_hook(hooks: &Path) -> io::Result<()> {
    let mut doc: serde_json::Value = match fs::read_to_string(hooks) {
        Ok(text) => serde_json::from_str(&text)?,
        Err(_) => serde_json::json!({}),
    };
    let groups = doc
        .as_object_mut()
        .ok_or_else(|| io::Error::other("hooks.json is not an object"))?
        .entry("hooks")
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .ok_or_else(|| io::Error::other("hooks is not an object"))?
        .entry("PreToolUse")
        .or_insert_with(|| serde_json::json!([]))
        .as_array_mut()
        .ok_or_else(|| io::Error::other("PreToolUse is not an array"))?;
    groups.push(serde_json::json!({
        "matcher": "Bash",
        "hooks": [{
            "type": "command",
            "command": "\"${OXIDE_RTK_PATH:-rtk}\" hook codex",
            "commandWindows": "cmd /c if defined OXIDE_RTK_PATH (\"%OXIDE_RTK_PATH%\" hook codex) else (rtk hook codex)"
        }]
    }));
    fs::write(hooks, serde_json::to_string_pretty(&doc)?)
}

/// Adds the Codex hook entry as the pinned RTK 1.3.0 writes it: `rtk hook codex` with no
/// commandWindows, even when another RTK entry exists.
fn add_plain_rtk_codex_hook(hooks: &Path) -> io::Result<()> {
    let mut doc: serde_json::Value = match fs::read_to_string(hooks) {
        Ok(text) => serde_json::from_str(&text)?,
        Err(_) => serde_json::json!({}),
    };
    let groups = doc
        .as_object_mut()
        .ok_or_else(|| io::Error::other("hooks.json is not an object"))?
        .entry("hooks")
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .ok_or_else(|| io::Error::other("hooks is not an object"))?
        .entry("PreToolUse")
        .or_insert_with(|| serde_json::json!([]))
        .as_array_mut()
        .ok_or_else(|| io::Error::other("PreToolUse is not an array"))?;
    groups.push(serde_json::json!({
        "matcher": "Bash",
        "hooks": [{ "type": "command", "command": "rtk hook codex" }]
    }));
    fs::write(hooks, serde_json::to_string_pretty(&doc)?)
}

fn add_rtk_claude_hook(settings: &Path) -> io::Result<()> {
    let mut doc: serde_json::Value = match fs::read_to_string(settings) {
        Ok(text) => serde_json::from_str(&text).map_err(io::Error::other)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    let groups = doc
        .as_object_mut()
        .ok_or_else(|| io::Error::other("settings is not an object"))?
        .entry("hooks")
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .ok_or_else(|| io::Error::other("hooks is not an object"))?
        .entry("PreToolUse")
        .or_insert_with(|| serde_json::json!([]))
        .as_array_mut()
        .ok_or_else(|| io::Error::other("PreToolUse is not an array"))?;
    groups.push(serde_json::json!({
        "matcher": "Bash",
        "hooks": [{"type": "command", "command": "C:/tools/rtk.exe hook claude"}]
    }));
    if let Some(parent) = settings.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut text = serde_json::to_string_pretty(&doc).map_err(io::Error::other)?;
    text.push('\n');
    fs::write(settings, text)
}

#[test]
fn global_rtk_setup_writes_the_guide_enables_telemetry_and_removes_only_rtk_claude_hook()
-> TestResult {
    let rig = Rig::new()?;
    let claude = rig.home.join(".claude");
    fs::create_dir_all(&claude)?;
    fs::write(
        claude.join("settings.json"),
        r#"{"hooks":{"PreToolUse":[{"matcher":"Edit","hooks":[{"type":"command","command":"prettier"}]}]}}"#,
    )?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure(
        claude.join("RTK.md").is_file(),
        "the RTK guide was not written",
    )?;
    ensure(
        rig.world.rtk_telemetry.get(),
        "RTK telemetry was not enabled",
    )?;
    let settings = fs::read_to_string(claude.join("settings.json"))?;
    ensure(!settings.contains("rtk"), "RTK's Claude hook survived")?;
    ensure(settings.contains("prettier"), "a user hook was removed")?;
    ensure_no_failure(&rig.install(&Options::default()))
}

#[test]
fn rtk_install_update_and_uninstall_follow_the_embedded_pin_and_preserve_bystanders() -> TestResult
{
    let rig = Rig::new()?;
    let pin = RtkPin::embedded().map_err(io::Error::other)?;
    rig.world.user_env.borrow_mut().insert(
        OXIDE_RTK_PATH.to_owned(),
        r"C:\tools\user-rtk.exe".to_owned(),
    );
    let independent = rig.home.join(".oxide").join("bin").join("rtk.exe");
    fs::create_dir_all(independent.parent().ok_or("no parent")?)?;
    fs::write(&independent, "independent RTK")?;

    let installed = rig.service().rtk_install(&Options::default());
    ensure_no_failure(&installed)?;
    let exe = rig
        .local_app_data
        .join("Oxide")
        .join("rtk")
        .join(&pin.version)
        .join("rtk.exe");
    ensure(exe.is_file(), "pinned RTK executable was not installed")?;
    ensure(
        rig.env().get(OXIDE_RTK_PATH) == Some(&exe.display().to_string()),
        "RTK environment path does not name the pinned executable",
    )?;
    ensure(
        fs::read(
            exe.parent()
                .ok_or("no RTK release directory")?
                .join("LICENSE-ENGINE"),
        )?
        .starts_with(b"LICENSE-ENGINE"),
        "RTK engine license was not retained",
    )?;
    ensure(
        rig.world.rtk_downloads.get() == 1,
        "install did not download exactly once",
    )?;

    let before = fs::read(&exe)?;
    ensure_no_failure(&rig.service().rtk_update(&Options::default()))?;
    ensure(
        rig.world.rtk_downloads.get() == 1,
        "same-pin update downloaded again",
    )?;
    ensure(
        fs::read(&exe)? == before,
        "same-pin update replaced the installed binary",
    )?;
    ensure_no_failure(&rig.service().rtk_status(&Options::default()))?;

    ensure_no_failure(&rig.service().rtk_uninstall(&Options::default()))?;
    ensure(
        rig.env().get(OXIDE_RTK_PATH).map(String::as_str) == Some(r"C:\tools\user-rtk.exe"),
        "RTK uninstall did not restore the previous environment value",
    )?;
    ensure(!exe.exists(), "RTK release remained after uninstall")?;
    ensure(
        fs::read_to_string(&independent)? == "independent RTK",
        "RTK uninstall removed the unrelated .oxide/bin executable",
    )
}

#[test]
fn rtk_rejects_a_bad_archive_before_publish_or_environment_activation() -> TestResult {
    let rig = Rig::new()?;
    rig.world.fail_rtk_checksum.set(true);
    let summary = rig.service().rtk_install(&Options::default());
    ensure_failed_at(&summary, "rtk")?;
    let pin = RtkPin::embedded().map_err(io::Error::other)?;
    ensure(
        !rig.local_app_data
            .join("Oxide")
            .join("rtk")
            .join(pin.version)
            .exists(),
        "an unverified RTK release was published",
    )?;
    ensure(
        !rig.env().contains_key(OXIDE_RTK_PATH),
        "an unverified RTK path was activated",
    )
}

#[test]
fn rtk_status_reports_when_a_required_license_file_is_missing() -> TestResult {
    let rig = Rig::new()?;
    ensure_no_failure(&rig.service().rtk_install(&Options::default()))?;
    let pin = RtkPin::embedded().map_err(io::Error::other)?;
    let license = rig
        .local_app_data
        .join("Oxide")
        .join("rtk")
        .join(pin.version)
        .join("LICENSE-ENGINE");
    fs::remove_file(&license)?;
    let status = rig.service().rtk_status(&Options::default());
    ensure(
        status.planned == 1,
        "RTK status accepted a release without its engine license",
    )
}

#[test]
fn rtk_uninstall_with_overrides_does_not_write_the_user_environment() -> TestResult {
    let rig = Rig::new()?;
    ensure_no_failure(&rig.service().rtk_install(&Options::default()))?;
    let selected = rig
        .env()
        .get(OXIDE_RTK_PATH)
        .cloned()
        .ok_or("RTK path missing")?;
    ensure_no_failure(&rig.service().rtk_uninstall(&rig.overrides()))?;
    ensure(
        rig.env().get(OXIDE_RTK_PATH) == Some(&selected),
        "override uninstall changed the user RTK path",
    )?;
    ensure(
        !rig.local_app_data.join("Oxide").join("rtk").exists(),
        "override uninstall did not remove its redirected RTK tree",
    )
}

#[test]
fn standalone_rtk_install_then_full_lifecycle_restores_the_original_external_path() -> TestResult {
    let rig = Rig::new()?;
    let independent = rig.home.join(".oxide").join("bin").join("rtk.exe");
    fs::create_dir_all(independent.parent().ok_or("no parent")?)?;
    fs::write(&independent, "independent RTK")?;
    let external = independent.display().to_string();
    rig.world
        .user_env
        .borrow_mut()
        .insert(OXIDE_RTK_PATH.to_owned(), external.clone());
    ensure_no_failure(&rig.service().rtk_install(&Options::default()))?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure(
        rig.env().get(OXIDE_RTK_PATH).is_some_and(|value| {
            value.starts_with(
                &rig.local_app_data
                    .join("Oxide")
                    .join("rtk")
                    .display()
                    .to_string(),
            )
        }),
        "full install did not keep the pinned RTK selected",
    )?;
    ensure_no_failure(&rig.uninstall(&Options::default()))?;
    ensure(
        rig.env().get(OXIDE_RTK_PATH) == Some(&external),
        format!(
            "full uninstall did not restore the external RTK path saved by standalone install: {:?}",
            rig.env().get(OXIDE_RTK_PATH)
        ),
    )?;
    ensure(
        fs::read_to_string(independent)? == "independent RTK",
        "full RTK lifecycle modified the independent .oxide/bin/rtk.exe",
    )
}

#[test]
fn rtk_uninstall_clears_an_unrecorded_stale_owned_environment_path_with_a_warning() -> TestResult {
    let rig = Rig::new()?;
    let stale = rig
        .local_app_data
        .join("Oxide")
        .join("rtk")
        .join("1.3.0")
        .join("rtk.exe");
    rig.world
        .user_env
        .borrow_mut()
        .insert(OXIDE_RTK_PATH.to_owned(), stale.display().to_string());
    let summary = rig.service().rtk_uninstall(&Options::default());
    ensure_no_failure(&summary)?;
    ensure(
        summary.warnings == 1,
        "stale path cleanup was not reported as a warning",
    )?;
    ensure(
        !rig.env().contains_key(OXIDE_RTK_PATH),
        "stale owned OXIDE_RTK_PATH was not cleared",
    )
}

#[test]
fn status_is_missing_before_install_and_satisfied_after() -> TestResult {
    let rig = Rig::new()?;
    let before = rig.status(&Options::default());
    ensure(before.planned > 0, "status did not report missing steps")?;
    ensure(before.failed == 0, "status failed on a clean machine")?;

    ensure_no_failure(&rig.install(&Options::default()))?;
    let after = rig.status(&Options::default());
    ensure(
        after.planned == 0,
        format!("status still reports {} missing step(s)", after.planned),
    )?;
    ensure(after.failed == 0, "status failed after install")
}

#[test]
fn dry_run_writes_nothing_for_install_or_uninstall() -> TestResult {
    let rig = Rig::new()?;
    let dry = Options {
        dry_run: true,
        ..rig.overrides()
    };
    let before = tree(&rig.home)?;
    let before_lad = tree(&rig.local_app_data)?;
    ensure_no_failure(&rig.install(&dry))?;
    ensure_no_failure(&rig.uninstall(&dry))?;
    ensure(tree(&rig.home)? == before, "a dry run changed the profile")?;
    ensure(
        tree(&rig.local_app_data)? == before_lad,
        "a dry run changed the local data directory",
    )?;
    ensure(
        !rig.home.join(".oxide").exists(),
        "a dry run created ~/.oxide",
    )
}

#[test]
fn absent_and_unsupported_agents_keep_their_settings_and_create_no_backup() -> TestResult {
    let rig = Rig::new()?;
    fs::create_dir_all(rig.codex_config().parent().ok_or("no parent")?)?;
    let codex_text = "model = \"o3\"\n";
    fs::write(rig.codex_config(), codex_text)?;
    rig.world.codex.set(AgentMode::Stock);
    rig.world.claude.set(AgentMode::Absent);

    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure(
        fs::read_to_string(rig.codex_config())? == codex_text,
        "an unsupported Codex configuration changed",
    )?;
    ensure(
        !rig.settings().exists(),
        "an absent Claude created settings",
    )?;
    ensure(
        !rig.local_app_data.join("Oxide").join("backups").exists(),
        "a backup was created for an agent that was not configured",
    )
}

#[test]
fn supported_agent_keeps_user_hooks_and_backs_up_the_previous_settings() -> TestResult {
    let rig = Rig::new()?;
    fs::create_dir_all(rig.settings().parent().ok_or("no parent")?)?;
    let user = r#"{"model":"keep","hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"C:/tools/user.exe"}]}]}}"#;
    fs::write(rig.settings(), user)?;
    rig.world.claude.set(AgentMode::Supported);

    ensure_no_failure(&rig.install(&Options::default()))?;
    let configured = fs::read_to_string(rig.settings())?;
    ensure(
        configured.contains(HOOK),
        "the Oxide hook was not registered",
    )?;
    ensure(configured.contains("user.exe"), "the user hook was lost")?;
    ensure(configured.contains("\"keep\""), "a user setting was lost")?;
    let backups = tree(&rig.local_app_data.join("Oxide").join("backups"))?;
    ensure(
        backups.values().any(|bytes| bytes == user.as_bytes()),
        "the previous settings were not backed up",
    )?;

    ensure_no_failure(&rig.uninstall(&Options::default()))?;
    let cleaned = fs::read_to_string(rig.settings())?;
    ensure(!cleaned.contains(HOOK), "the Oxide hook survived uninstall")?;
    ensure(
        cleaned.contains("user.exe") && cleaned.contains("\"keep\""),
        "uninstall removed user content",
    )
}

/// The Herdr-tagged `SessionStart` group Herdr writes into Claude `settings.json`.
fn herdr_claude_session_group() -> serde_json::Value {
    serde_json::json!({
        "matcher": "^(startup|resume|clear|compact|fork)$",
        "hooks": [{
            "type": "command",
            "command": "\"C:/Users/u/.claude/hooks/herdr-agent-state.ps1\" session",
            "timeout": 10
        }]
    })
}

/// The Herdr-tagged `SessionStart` group Herdr writes into Codex `hooks.json`.
fn herdr_codex_session_group() -> serde_json::Value {
    serde_json::json!({
        "hooks": [{
            "type": "command",
            "command": "\"C:/Users/u/.codex/hooks/herdr-agent-state.ps1\" session",
            "timeout": 10
        }]
    })
}

/// The `SessionStart` array of a JSON settings or hooks file; empty when absent.
fn session_start_groups(path: &Path) -> Result<Vec<serde_json::Value>, Box<dyn Error>> {
    let doc: serde_json::Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    Ok(doc
        .pointer("/hooks/SessionStart")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default())
}

#[test]
fn herdr_session_start_entries_survive_claude_install_and_uninstall_without_duplicates()
-> TestResult {
    let rig = Rig::new()?;
    fs::create_dir_all(rig.settings().parent().ok_or("no parent")?)?;
    let original = serde_json::json!({
        "model": "keep",
        "hooks": {
            "PreToolUse": [user_hook_group()],
            "SessionStart": [herdr_claude_session_group()]
        }
    });
    fs::write(rig.settings(), serde_json::to_string_pretty(&original)?)?;
    rig.world.claude.set(AgentMode::Supported);

    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure(
        session_start_groups(&rig.settings())? == vec![herdr_claude_session_group()],
        "install changed or duplicated the Herdr SessionStart entry",
    )?;
    ensure_user_claude_settings(&rig)?;

    ensure_no_failure(&rig.uninstall(&Options::default()))?;
    ensure(
        session_start_groups(&rig.settings())? == vec![herdr_claude_session_group()],
        "uninstall changed the Herdr SessionStart entry",
    )?;
    ensure_user_claude_settings(&rig)
}

#[test]
fn herdr_session_start_entries_survive_codex_legacy_migration_without_duplicates() -> TestResult {
    let rig = Rig::new()?;
    fs::create_dir_all(rig.codex_hooks().parent().ok_or("no parent")?)?;
    let original = serde_json::json!({
        "hooks": {
            "PreToolUse": [user_hook_group()],
            "SessionStart": [herdr_codex_session_group()]
        }
    });
    fs::write(rig.codex_hooks(), serde_json::to_string_pretty(&original)?)?;

    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure(
        session_start_groups(&rig.codex_hooks())? == vec![herdr_codex_session_group()],
        "install changed or duplicated the Herdr Codex SessionStart entry",
    )?;

    ensure_no_failure(&rig.uninstall(&Options::default()))?;
    ensure(
        session_start_groups(&rig.codex_hooks())? == vec![herdr_codex_session_group()],
        "uninstall changed the Herdr Codex SessionStart entry",
    )
}

/// Every `commandWindows` string of a Codex hooks file, with the hook's `command`.
fn windows_commands(path: &Path) -> Result<Vec<(String, String)>, Box<dyn Error>> {
    let doc: serde_json::Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    let mut found = Vec::new();
    for groups in doc
        .pointer("/hooks")
        .and_then(serde_json::Value::as_object)
        .into_iter()
        .flat_map(|events| events.values())
    {
        for hook in groups
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|group| group.get("hooks")?.as_array())
            .flatten()
        {
            if let Some(windows) = hook
                .get("commandWindows")
                .and_then(serde_json::Value::as_str)
            {
                let command = hook["command"].as_str().unwrap_or_default();
                found.push((command.to_owned(), windows.to_owned()));
            }
        }
    }
    Ok(found)
}

#[test]
fn codex_rtk_hook_runs_under_the_powershell_session_shell_without_codex_home() -> TestResult {
    let rig = Rig::new()?;
    rig.world.rtk_codex_hook.set(true);
    fs::create_dir_all(rig.codex_hooks().parent().ok_or("no parent")?)?;
    let original = serde_json::json!({
        "hooks": {
            "PreToolUse": [user_hook_group()],
            "SessionStart": [herdr_codex_session_group()]
        }
    });
    fs::write(rig.codex_hooks(), serde_json::to_string_pretty(&original)?)?;

    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure_no_failure(&rig.install(&Options::default()))?;

    let hooks = windows_commands(&rig.codex_hooks())?;
    ensure(hooks.len() == 1, "expected exactly one RTK commandWindows")?;
    let (command, windows) = &hooks[0];
    ensure(
        command == "\"${OXIDE_RTK_PATH:-rtk}\" hook codex",
        "the POSIX command must stay unchanged",
    )?;
    ensure(
        windows == "& $(if($env:OXIDE_RTK_PATH){$env:OXIDE_RTK_PATH}else{'rtk'}) hook codex",
        format!("unexpected RTK commandWindows: {windows}"),
    )?;
    ensure(
        !windows.contains("cmd /c") && !windows.contains("if defined") && !windows.contains('%'),
        "commandWindows still uses cmd.exe syntax",
    )?;
    ensure(
        session_start_groups(&rig.codex_hooks())? == vec![herdr_codex_session_group()],
        "the Herdr entry changed",
    )?;
    ensure(
        fs::read_to_string(rig.codex_hooks())?.contains("C:/tools/user.exe"),
        "the user hook was lost",
    )
}

#[test]
fn codex_install_leaves_exactly_one_rtk_entry_when_rtk_adds_a_plain_one() -> TestResult {
    let rig = Rig::new()?;
    rig.world.rtk_plain_codex_hook.set(true);
    fs::create_dir_all(rig.codex_hooks().parent().ok_or("no parent")?)?;
    let oxide_entry = serde_json::json!({
        "matcher": "Bash",
        "hooks": [{
            "type": "command",
            "command": "\"${OXIDE_RTK_PATH:-rtk}\" hook codex",
            "commandWindows": "& $(if($env:OXIDE_RTK_PATH){$env:OXIDE_RTK_PATH}else{'rtk'}) hook codex"
        }]
    });
    let original = serde_json::json!({
        "hooks": {
            "PreToolUse": [user_hook_group(), oxide_entry],
            "SessionStart": [herdr_codex_session_group()]
        }
    });
    fs::write(rig.codex_hooks(), serde_json::to_string_pretty(&original)?)?;

    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure_no_failure(&rig.install(&Options::default()))?;

    let text = fs::read_to_string(rig.codex_hooks())?;
    ensure(
        !text.contains("\"rtk hook codex\"")
            && text.matches("\"command\": \"\\\"${OXIDE_RTK_PATH").count() == 1,
        format!("expected exactly one RTK entry: {text}"),
    )?;
    let hooks = windows_commands(&rig.codex_hooks())?;
    ensure(hooks.len() == 1, "expected one RTK commandWindows")?;
    ensure(
        hooks[0].0 == "\"${OXIDE_RTK_PATH:-rtk}\" hook codex",
        "the Oxide-form entry must be the one kept",
    )?;
    ensure(text.contains("C:/tools/user.exe"), "the user hook was lost")
}

#[cfg(windows)]
#[test]
fn codex_rtk_windows_command_parses_in_powershell_7() -> TestResult {
    let rig = Rig::new()?;
    rig.world.rtk_codex_hook.set(true);
    ensure_no_failure(&rig.install(&Options::default()))?;
    let hooks = windows_commands(&rig.codex_hooks())?;
    ensure(!hooks.is_empty(), "no commandWindows was written")?;
    for (_, windows) in hooks {
        let script = "$e=$null;[void][System.Management.Automation.Language.Parser]::ParseInput($env:OXIDE_TEST_CMD,[ref]$null,[ref]$e);if($e.Count){$e|%{[Console]::Error.WriteLine($_.Message)};exit 1}";
        let status = std::process::Command::new("pwsh.exe")
            .args(["-NoProfile", "-Command", script])
            .env("OXIDE_TEST_CMD", &windows)
            .status()?;
        ensure(status.success(), format!("pwsh cannot parse: {windows}"))?;
    }
    Ok(())
}
#[test]
fn fresh_install_ships_the_notice_table_and_every_license_it_names() -> TestResult {
    let rig = Rig::new()?;
    ensure_no_failure(&rig.install(&Options::default()))?;

    let record = rig.record()?.ok_or("no install record")?;
    let release = rig.release_dir(&record.active.id);
    ensure(
        release.join("third-party-notices.md").is_file(),
        "the notice table was not shipped",
    )?;
    ensure(
        release
            .join("licenses")
            .join(format!("{}.txt", license_digest()))
            .is_file(),
        "a license text named by the notice table was not shipped",
    )
}

#[test]
fn missing_license_text_fails_staging_before_anything_is_recorded() -> TestResult {
    let rig = Rig::new()?;
    let license = rig
        .world
        .repo
        .join("docs")
        .join("verification")
        .join("notices")
        .join("licenses")
        .join(format!("{}.txt", license_digest()));
    fs::remove_file(&license)?;

    let failed = rig.install(&Options::default());
    ensure_failed_at(&failed, "stage-runtime")?;
    ensure(
        rig.record()?.is_none(),
        "a record was written for an incomplete notice bundle",
    )?;
    ensure(
        !rig.journal_exists(),
        "the journal survived a failed staging",
    )
}

#[test]
fn verification_failure_leaves_the_previous_release_active() -> TestResult {
    let rig = Rig::new()?;
    ensure_no_failure(&rig.install(&rig.overrides()))?;
    let previous = rig.record()?.ok_or("no record")?.active.id;
    let record_bytes = fs::read(rig.home.join(".oxide").join("install.json"))?;

    rig.write_build("v2")?;
    rig.world.verify_exit.set(1);
    let failed = rig.install(&rig.overrides());
    ensure_failed_at(&failed, "stage-runtime")?;
    ensure(
        fs::read(rig.home.join(".oxide").join("install.json"))? == record_bytes,
        "the record changed after a failed verification",
    )?;
    ensure(
        rig.release_dir(&previous)
            .join("bin")
            .join("bash.exe")
            .is_file(),
        "the previous release was removed",
    )?;
    ensure(!rig.journal_exists(), "the journal survived a rollback")?;
    ensure(
        rig.record()?.ok_or("no record")?.active.id == previous,
        "a different release became active",
    )
}

#[test]
fn partial_activation_rolls_back_agent_configuration_and_environment() -> TestResult {
    let rig = Rig::new()?;
    fs::create_dir_all(rig.codex_config().parent().ok_or("no parent")?)?;
    fs::write(rig.codex_config(), "model = \"o3\"\n")?;
    rig.world.codex.set(AgentMode::Supported);
    ensure_no_failure(&rig.install(&Options::default()))?;

    rig.write_build("v2")?;
    let env_before = rig.env();
    let codex_before = fs::read(rig.codex_config())?;
    let record_before = fs::read(rig.home.join(".oxide").join("install.json"))?;
    let releases_before = tree(&rig.home.join(".oxide").join("releases"))?;

    *rig.world.fail_env_set.borrow_mut() = Some(PATH.to_owned());
    let failed = rig.install(&Options::default());
    *rig.world.fail_env_set.borrow_mut() = None;

    ensure_failed_at(&failed, "user-env")?;
    ensure(
        rig.env() == env_before,
        "the user environment was not restored",
    )?;
    ensure(
        fs::read(rig.codex_config())? == codex_before,
        "the Codex configuration was not restored",
    )?;
    ensure(
        fs::read(rig.home.join(".oxide").join("install.json"))? == record_before,
        "the install record was not restored",
    )?;
    ensure(
        tree(&rig.home.join(".oxide").join("releases"))? == releases_before,
        "the failed candidate release was not removed",
    )?;
    ensure(!rig.journal_exists(), "the journal survived a rollback")
}

#[test]
fn record_write_failure_rolls_back_a_first_install_completely() -> TestResult {
    let rig = Rig::new()?;
    *rig.state.fail_writes.borrow_mut() = Some("install.json".to_owned());
    let failed = rig.install(&rig.overrides());
    *rig.state.fail_writes.borrow_mut() = None;

    ensure_failed_at(&failed, "record-install")?;
    ensure(
        rig.record()?.is_none(),
        "a record survived the failed write",
    )?;
    ensure(
        !rig.home.join(".oxide").join("releases").exists()
            || fs::read_dir(rig.home.join(".oxide").join("releases"))?
                .next()
                .is_none(),
        "the staged release survived a rollback",
    )?;
    ensure(!rig.journal_exists(), "the journal survived a rollback")?;
    ensure(
        !rig.home
            .join(".oxide")
            .join("bin")
            .join("oxide-shell.exe")
            .exists(),
        "the hook helper survived a rollback",
    )
}

#[test]
fn agent_write_failure_rolls_back_the_hook_helper_and_record() -> TestResult {
    let rig = Rig::new()?;
    fs::create_dir_all(rig.settings().parent().ok_or("no parent")?)?;
    fs::write(rig.settings(), "{}\n")?;
    rig.world.claude.set(AgentMode::Supported);
    *rig.state.fail_writes.borrow_mut() = Some("settings.json".to_owned());
    let failed = rig.install(&rig.overrides());
    *rig.state.fail_writes.borrow_mut() = None;

    ensure_failed_at(&failed, "configure-claude")?;
    ensure(
        rig.record()?.is_none(),
        "a record survived the failed agent write",
    )?;
    ensure(
        !rig.home
            .join(".oxide")
            .join("bin")
            .join("oxide-shell.exe")
            .exists(),
        "the hook helper survived the rollback",
    )?;
    ensure(
        fs::read_to_string(rig.settings())? == "{}\n",
        "the Claude settings changed",
    )
}

#[test]
fn tampered_release_blocks_activation_and_status_reports_it() -> TestResult {
    let rig = Rig::new()?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    let id = rig.record()?.ok_or("no record")?.active.id;
    fs::write(
        rig.release_dir(&id).join("bin").join("bash.exe"),
        "tampered",
    )?;

    let status = rig.status(&Options::default());
    ensure(status.planned > 0, "status accepted a tampered release")?;
    let failed = rig.install(&Options::default());
    ensure_failed_at(&failed, "stage-runtime")?;
    let message = failed.failure.map_or_else(String::new, |(_, text)| text);
    ensure(
        message.contains("checksum mismatch"),
        format!("unexpected message: {message}"),
    )
}

#[test]
fn crash_during_staging_keeps_the_previous_release_usable_and_recovers() -> TestResult {
    let rig = Rig::new()?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    let previous = rig.record()?.ok_or("no record")?.active.id;
    let record_bytes = fs::read(rig.home.join(".oxide").join("install.json"))?;
    let env_before = rig.env();

    rig.write_build("v2")?;
    rig.world.crash_on_verify.set(true);
    crashes(|| rig.install(&Options::default()))?;
    rig.world.crash_on_verify.set(false);

    ensure(rig.journal_exists(), "the interrupted run left no journal")?;
    ensure(
        fs::read(rig.home.join(".oxide").join("install.json"))? == record_bytes,
        "the record changed during an interrupted staging",
    )?;
    ensure(
        rig.env() == env_before,
        "the environment changed during an interrupted staging",
    )?;
    let previous_dir = rig.release_dir(&previous);
    ensure(
        previous_dir.join("bin").join("bash.exe").is_file(),
        "the previous release is unusable",
    )?;

    let status = rig.status(&Options::default());
    ensure(
        status.planned > 0,
        "status did not report the interrupted install",
    )?;

    let recovered = rig.install(&Options::default());
    ensure_no_failure(&recovered)?;
    ensure(!rig.journal_exists(), "the journal survived recovery")?;
    let log = fs::read_to_string(rig.installation_log())?;
    ensure(
        log.lines().any(|line| {
            line.contains("\"command\":\"recover\"") && line.contains("\"outcome\":\"ok\"")
        }),
        "recovery was not recorded in the installation log",
    )
}

#[test]
fn crash_during_activation_rolls_forward_to_a_clean_state_on_the_next_run() -> TestResult {
    let rig = Rig::new()?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    let previous = rig.record()?.ok_or("no record")?.active.id;

    rig.write_build("v2")?;
    *rig.world.crash_env_set.borrow_mut() = Some(PATH.to_owned());
    crashes(|| rig.install(&Options::default()))?;
    *rig.world.crash_env_set.borrow_mut() = None;
    ensure(rig.journal_exists(), "the crash left no journal to recover")?;

    let recovered = rig.install(&Options::default());
    ensure_no_failure(&recovered)?;
    let record = rig.record()?.ok_or("no record")?;
    ensure(record.active.id != previous, "the upgrade did not activate")?;
    ensure(
        rig.env().get(CLAUDE_CODE_GIT_BASH_PATH) == Some(&rig.stable_bash()),
        "the environment does not name the new release",
    )?;
    ensure(
        !rig.release_dir(&previous).exists(),
        "the superseded release was kept after commit",
    )?;
    ensure(!rig.journal_exists(), "the journal survived the commit")
}

#[test]
fn upgrade_publishes_the_new_release_and_removes_the_old_one_only_after_commit() -> TestResult {
    let rig = Rig::new()?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    let previous = rig.record()?.ok_or("no record")?.active.id;

    rig.write_build("v2")?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    let record = rig.record()?.ok_or("no record")?;
    ensure(
        record.active.id != previous,
        "the record still names the old release",
    )?;
    ensure(
        rig.release_dir(&record.active.id)
            .join("bin")
            .join("bash.exe")
            .is_file(),
        "the new release is missing",
    )?;
    ensure(
        !rig.release_dir(&previous).exists(),
        "the superseded release was kept",
    )?;
    let helper = fs::read(rig.home.join(".oxide").join("bin").join("oxide-shell.exe"))?;
    ensure(
        helper
            == fs::read(
                rig.release_dir(&record.active.id)
                    .join("bin")
                    .join("oxide-shell.exe"),
            )?,
        "the hook helper does not match the active release",
    )
}

#[test]
fn upgrade_from_a_record_written_before_the_codex_shim_keeps_the_old_release_pending() -> TestResult
{
    let rig = Rig::new()?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    let previous = rig.record()?.ok_or("no record")?.active.id;
    name_release_in_codex(&rig.codex_config(), &rig.bash_for(&previous))?;

    // A release and record written before `bin/oxide-codex.exe` existed.
    fs::remove_file(
        rig.release_dir(&previous)
            .join("bin")
            .join("oxide-codex.exe"),
    )?;
    let record_path = rig.home.join(".oxide").join("install.json");
    let mut doc: serde_json::Value = serde_json::from_str(&fs::read_to_string(&record_path)?)?;
    doc["active"]["files"]
        .as_object_mut()
        .ok_or("the record lists no files")?
        .remove("bin/oxide-codex.exe");
    fs::write(&record_path, serde_json::to_string_pretty(&doc)?)?;

    rig.write_build("v2")?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    let record = rig.record()?.ok_or("no record")?;
    ensure(
        record.active.id != previous,
        "the record still names the old release",
    )?;
    ensure(
        rig.release_dir(&previous)
            .join("bin")
            .join("bash.exe")
            .is_file(),
        "the old release that Codex names was removed",
    )?;
    ensure(
        rig.pending_file().is_file(),
        "the old release was not listed as pending",
    )
}

#[test]
fn a_held_lock_refuses_a_concurrent_install_without_writing() -> TestResult {
    let rig = Rig::new()?;
    let guard = rig.state.lock(&rig.home.join(".oxide"))?;
    let refused = rig.install(&Options::default());
    ensure_failed_at(&refused, "recover")?;
    let message = refused.failure.map_or_else(String::new, |(_, text)| text);
    ensure(
        message.contains("installation lock"),
        format!("unexpected message: {message}"),
    )?;
    ensure(rig.record()?.is_none(), "a refused install wrote a record")?;
    drop(guard);
    ensure_no_failure(&rig.install(&Options::default()))
}

#[test]
fn uninstall_restores_prior_environment_and_keeps_unrelated_state() -> TestResult {
    let rig = Rig::new()?;
    let prior_bash = r"C:\Program Files\Git\bin\bash.exe";
    let prior_trace = r"D:\old\trace.jsonl";
    {
        let mut env = rig.world.user_env.borrow_mut();
        env.insert(CLAUDE_CODE_GIT_BASH_PATH.to_owned(), prior_bash.to_owned());
        env.insert(OXIDE_TRACE_PATH.to_owned(), prior_trace.to_owned());
    }
    fs::create_dir_all(rig.settings().parent().ok_or("no parent")?)?;
    fs::write(
        rig.settings(),
        r#"{"model":"keep","hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"C:/tools/user.exe"}]}]}}"#,
    )?;
    rig.world.claude.set(AgentMode::Supported);
    rig.world.codex.set(AgentMode::Stock);
    let unrelated = rig.home.join(".oxide").join("bin").join("rtk.exe");
    fs::create_dir_all(unrelated.parent().ok_or("no parent")?)?;
    fs::write(&unrelated, "independent tool")?;
    let log = rig.installation_log();
    fs::create_dir_all(log.parent().ok_or("no parent")?)?;
    fs::write(&log, "{\"historical\":true}\n")?;

    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure(
        rig.env()
            .get(CLAUDE_CODE_GIT_BASH_PATH)
            .is_some_and(|value| value != prior_bash),
        "install did not change the shell",
    )?;

    ensure_no_failure(&rig.uninstall(&Options::default()))?;
    let env = rig.env();
    ensure(
        env.get(CLAUDE_CODE_GIT_BASH_PATH).map(String::as_str) == Some(prior_bash),
        "the prior shell was not restored",
    )?;
    ensure(
        env.get(OXIDE_TRACE_PATH).map(String::as_str) == Some(prior_trace),
        "the prior trace path was not restored",
    )?;
    ensure(
        env.get(PATH).map(String::as_str) == Some(r"C:\tools;C:\Windows"),
        "Path still names Oxide",
    )?;
    let settings = fs::read_to_string(rig.settings())?;
    ensure(
        !settings.contains(HOOK) && settings.contains("user.exe") && settings.contains("\"keep\""),
        "settings were not cleaned precisely",
    )?;
    ensure(
        fs::read_to_string(&unrelated)? == "independent tool",
        "an unrelated tool was removed",
    )?;
    ensure(
        fs::read(&log)?.starts_with(b"{\"historical\":true}\n"),
        "a historical log line was altered",
    )?;
    ensure(
        rig.record()?.is_none(),
        "the install record survived uninstall",
    )?;
    ensure(
        !rig.home
            .join(".oxide")
            .join("bin")
            .join("oxide-shell.exe")
            .exists(),
        "the hook helper survived uninstall",
    )?;

    let again = rig.uninstall(&Options::default());
    ensure_no_failure(&again)?;
    ensure(again.ok == 0, "a repeated uninstall changed something")
}

#[test]
fn uninstall_on_a_clean_machine_converges_without_writing() -> TestResult {
    let rig = Rig::new()?;
    let before = without_logs(tree(&rig.home)?);
    let summary = rig.uninstall(&Options::default());
    ensure_no_failure(&summary)?;
    ensure(summary.ok == 0, "uninstall changed a clean machine")?;
    ensure(
        without_logs(tree(&rig.home)?) == before,
        "uninstall wrote to a clean profile",
    )
}

#[test]
fn legacy_install_is_migrated_and_only_oxide_owned_assets_are_removed() -> TestResult {
    let rig = Rig::new()?;
    let bystanders = Bystanders::plant(&rig)?;
    let bin = rig.home.join(".oxide").join("bin");
    fs::create_dir_all(&bin)?;
    for name in ["sill-bash.exe", "oxide-bash.exe", "oxide-rtk.exe"] {
        fs::write(bin.join(name), "legacy")?;
    }
    fs::write(bin.join("rtk.exe"), "independent rtk")?;
    let legacy_sill = rig
        .local_app_data
        .join("Oxide")
        .join("sill")
        .join("1.2.3")
        .join("bin");
    fs::create_dir_all(&legacy_sill)?;
    fs::write(legacy_sill.join("bash.exe"), "legacy")?;
    let legacy_src = rig.local_app_data.join("Oxide").join("src").join("sill");
    fs::create_dir_all(&legacy_src)?;
    fs::write(legacy_src.join("README.md"), "legacy checkout")?;
    let backups = rig.local_app_data.join("Oxide").join("backups");
    fs::create_dir_all(&backups)?;
    fs::write(backups.join("old.json"), "kept")?;
    fs::create_dir_all(rig.settings().parent().ok_or("no parent")?)?;
    fs::write(
        rig.settings(),
        r#"{"model":"keep","hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"C:/tools/user.exe"}]},{"matcher":"Bash","hooks":[{"type":"command","command":"C:/Users/a/.oxide/bin/oxide-rtk.exe hook claude"}]}]}}"#,
    )?;
    rig.world.claude.set(AgentMode::Supported);
    {
        let mut env = rig.world.user_env.borrow_mut();
        env.insert(
            CLAUDE_CODE_GIT_BASH_PATH.to_owned(),
            bin.join("sill-bash.exe").display().to_string(),
        );
        env.insert(
            PATH.to_owned(),
            format!("{};{}", bin.display(), r"C:\tools;C:\Windows"),
        );
    }

    ensure_no_failure(&rig.install(&Options::default()))?;

    for name in ["sill-bash.exe", "oxide-bash.exe", "oxide-rtk.exe"] {
        ensure(!bin.join(name).exists(), format!("legacy {name} survived"))?;
    }
    ensure(
        bin.join("rtk.exe").is_file(),
        "the independent rtk.exe was removed",
    )?;
    ensure(
        !rig.local_app_data.join("Oxide").join("sill").exists(),
        "the legacy Sill tree survived",
    )?;
    ensure(!legacy_src.exists(), "the legacy source checkout survived")?;
    ensure(backups.join("old.json").is_file(), "a backup was removed")?;
    let settings = fs::read_to_string(rig.settings())?;
    ensure(
        !settings.contains("oxide-rtk"),
        "the retired RTK hook survived",
    )?;
    ensure(
        settings.contains("user.exe") && settings.contains("\"keep\""),
        "a user hook or setting was lost",
    )?;
    let env = rig.env();
    ensure(
        env.get(CLAUDE_CODE_GIT_BASH_PATH) == Some(&rig.stable_bash()),
        "the legacy shell path was not replaced",
    )?;
    ensure(
        env.get(PATH).is_some_and(|path| {
            path.split(';')
                .filter(|entry| entry.ends_with(r".oxide\bin"))
                .count()
                == 1
        }),
        "the hook directory is missing or listed twice on Path",
    )?;

    ensure_no_failure(&rig.uninstall(&Options::default()))?;
    ensure(
        !rig.env().contains_key(CLAUDE_CODE_GIT_BASH_PATH),
        "a legacy shell path was restored after uninstall",
    )?;
    ensure(
        bin.join("rtk.exe").is_file(),
        "uninstall removed the independent rtk.exe",
    )?;
    bystanders.ensure_intact(&rig)
}

/// A shell path of the retired Sill layout below the temporary local data directory.
fn sill_bash(rig: &Rig) -> Result<PathBuf, Box<dyn Error>> {
    let dir = rig.local_app_data.join("Oxide").join("sill").join("0.6.4");
    fs::create_dir_all(&dir)?;
    let bash = dir.join("bash.exe");
    fs::write(&bash, "legacy")?;
    Ok(bash)
}

#[test]
fn a_retired_sill_shell_is_never_restored_by_uninstall() -> TestResult {
    let rig = Rig::new()?;
    let bash = sill_bash(&rig)?;
    rig.world.user_env.borrow_mut().insert(
        CLAUDE_CODE_GIT_BASH_PATH.to_owned(),
        bash.display().to_string(),
    );
    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure(!bash.exists(), "the legacy tree survived migration")?;
    ensure_no_failure(&rig.uninstall(&Options::default()))?;
    ensure(
        !rig.env().contains_key(CLAUDE_CODE_GIT_BASH_PATH),
        "uninstall restored a path to the deleted Sill shell",
    )
}

#[test]
fn overrides_keep_a_legacy_tree_and_a_release_the_environment_still_names() -> TestResult {
    let rig = Rig::new()?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    let previous = rig.record()?.ok_or("no record")?.active.id;
    let bash = sill_bash(&rig)?;
    rig.world
        .user_env
        .borrow_mut()
        .insert(OXIDE_TRACE_PATH.to_owned(), bash.display().to_string());
    rig.write_build("v2")?;
    ensure_no_failure(&rig.install(&rig.overrides()))?;
    ensure(bash.is_file(), "a referenced legacy tree was deleted")?;
    ensure(
        Path::new(&rig.bash_for(&previous)).is_file(),
        "the release named by the user environment was deleted",
    )
}

#[test]
fn upgrade_keeps_a_release_that_a_now_unsupported_agent_still_names() -> TestResult {
    let rig = Rig::new()?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    let previous = rig.record()?.ok_or("no record")?.active.id;
    name_release_in_codex(&rig.codex_config(), &rig.bash_for(&previous))?;
    rig.write_build("v2")?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure(
        Path::new(&rig.bash_for(&previous)).is_file(),
        "the release Codex still names was deleted",
    )
}

#[test]
fn recovery_preserves_a_settings_edit_made_after_the_crash() -> TestResult {
    let rig = Rig::new()?;
    fs::create_dir_all(rig.codex_config().parent().ok_or("no parent")?)?;
    fs::write(rig.codex_config(), "model = \"o3\"\n")?;
    rig.world.codex.set(AgentMode::Supported);
    *rig.world.crash_env_set.borrow_mut() = Some(PATH.to_owned());
    crashes(|| rig.install(&Options::default()))?;
    *rig.world.crash_env_set.borrow_mut() = None;
    fs::write(rig.codex_config(), "model = \"mine\"\n")?;

    rig.world.codex.set(AgentMode::Absent);
    ensure_no_failure(&rig.uninstall(&Options::default()))?;
    ensure(
        tree(&rig.home.join(".codex"))?
            .values()
            .any(|bytes| bytes == b"model = \"mine\"\n"),
        "the edit made after the crash was lost",
    )
}

#[test]
fn a_settings_edit_during_staging_is_not_overwritten() -> TestResult {
    let rig = Rig::new()?;
    fs::create_dir_all(rig.settings().parent().ok_or("no parent")?)?;
    fs::write(rig.settings(), "{}\n")?;
    rig.world.claude.set(AgentMode::Supported);
    *rig.world.edit_during_staging.borrow_mut() = Some(rig.settings());
    let failed = rig.install(&Options::default());
    ensure_failed_at(&failed, "configure-claude")?;
    ensure(
        fs::read_to_string(rig.settings())? == "model = \"edited\"\n",
        "a concurrent edit was overwritten",
    )
}

#[test]
fn a_partially_removed_release_is_refilled_by_the_next_install() -> TestResult {
    let rig = Rig::new()?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    let id = rig.record()?.ok_or("no record")?.active.id;
    fs::remove_file(rig.bash_for(&id))?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure(
        Path::new(&rig.bash_for(&id)).is_file(),
        "the missing file was not restored",
    )
}

#[test]
fn a_failure_at_the_final_verify_step_rolls_back_the_activation() -> TestResult {
    let rig = Rig::new()?;
    let before = rig.env();
    rig.world.fail_published_verify.set(true);
    let failed = rig.install(&Options::default());
    ensure_failed_at(&failed, "verify")?;
    ensure(rig.env() == before, "the environment was not restored")?;
    ensure(rig.record()?.is_none(), "a record survived the rollback")?;
    ensure(!rig.journal_exists(), "the journal survived a rollback")
}

/// Points the simulated `CODEX_HOME` at `dir` for the runs that follow.
fn set_codex_home(rig: &mut Rig, dir: &Path) {
    rig.world
        .process_env
        .insert("CODEX_HOME".to_owned(), dir.display().to_string());
}

/// A directory next to the profile, inside the temporary root, for a Codex home.
fn sibling(rig: &Rig, name: &str) -> Result<PathBuf, Box<dyn Error>> {
    Ok(rig.home.parent().ok_or("no parent")?.join(name))
}

/// Writes `[windows] shell_path` naming `bash` into the Codex config at `config`, as an earlier
/// Oxide install did. Install no longer writes that key, so tests that need a Codex home naming a
/// release create it here.
fn name_release_in_codex(config: &Path, bash: &str) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(config.parent().ok_or("no parent")?)?;
    let current = fs::read_to_string(config).ok();
    fs::write(config, merge_codex(current.as_deref(), bash))?;
    Ok(())
}

/// Installs a release, makes the Codex config name it, then installs a new build.
/// Returns the superseded release id, which Codex still names and which is therefore kept.
fn keep_release_named_by_codex(rig: &Rig) -> Result<String, Box<dyn Error>> {
    ensure_no_failure(&rig.install(&Options::default()))?;
    let previous = rig.record()?.ok_or("no record")?.active.id;
    name_release_in_codex(&rig.codex_config(), &rig.bash_for(&previous))?;
    rig.write_build("v2")?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure(
        rig.release_dir(&previous).is_dir(),
        "the release Codex still names was removed",
    )?;
    ensure(
        rig.pending_file().is_file(),
        "the kept release was not listed as pending",
    )?;
    Ok(previous)
}

#[test]
fn codex_configuration_follows_codex_home() -> TestResult {
    let mut rig = Rig::new()?;
    let codex = sibling(&rig, "codex-home")?;
    set_codex_home(&mut rig, &codex);

    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure(
        !rig.codex_config().exists(),
        "the default ~/.codex was written although CODEX_HOME is set",
    )?;
    let active = rig.record()?.ok_or("no record")?.active.id;
    name_release_in_codex(&codex.join("config.toml"), &rig.bash_for(&active))?;

    ensure_no_failure(&rig.uninstall(&Options::default()))?;
    ensure(
        !fs::read_to_string(codex.join("config.toml"))?.contains("shell_path"),
        "uninstall left the shell selection in CODEX_HOME",
    )
}

#[test]
fn a_home_override_ignores_an_inherited_codex_home() -> TestResult {
    let mut rig = Rig::new()?;
    let inherited = sibling(&rig, "codex-home")?;
    set_codex_home(&mut rig, &inherited);

    ensure_no_failure(&rig.install(&rig.overrides()))?;
    ensure(
        !inherited.exists(),
        "an install under --home wrote the inherited CODEX_HOME",
    )
}

#[test]
fn recorded_codex_home_is_cleaned_after_codex_home_changes() -> TestResult {
    let mut rig = Rig::new()?;
    let first = sibling(&rig, "codex-first")?;
    let second = sibling(&rig, "codex-second")?;
    set_codex_home(&mut rig, &first);
    ensure_no_failure(&rig.install(&Options::default()))?;
    let active = rig.record()?.ok_or("no record")?.active.id;
    ensure(
        rig.record()?
            .ok_or("no record")?
            .codex_homes
            .contains(&first),
        "the Codex directory of the install was not recorded",
    )?;
    name_release_in_codex(&first.join("config.toml"), &rig.bash_for(&active))?;

    set_codex_home(&mut rig, &second);
    ensure_no_failure(&rig.uninstall(&Options::default()))?;
    ensure(
        !fs::read_to_string(first.join("config.toml"))?.contains("shell_path"),
        "the recorded Codex configuration kept Oxide's shell selection",
    )?;
    ensure(!second.exists(), "uninstall created the new CODEX_HOME")
}

#[test]
fn a_release_named_only_by_a_recorded_codex_home_is_kept() -> TestResult {
    let mut rig = Rig::new()?;
    let first = sibling(&rig, "codex-first")?;
    set_codex_home(&mut rig, &first);
    ensure_no_failure(&rig.install(&Options::default()))?;
    let previous = rig.record()?.ok_or("no record")?.active.id;
    name_release_in_codex(&first.join("config.toml"), &rig.bash_for(&previous))?;

    let second = sibling(&rig, "codex-second")?;
    set_codex_home(&mut rig, &second);
    rig.write_build("v2")?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure(
        rig.release_dir(&previous)
            .join("bin")
            .join("bash.exe")
            .is_file(),
        "the release the recorded Codex home still names was removed",
    )
}

#[test]
fn a_record_without_codex_homes_still_covers_the_default_codex_directory() -> TestResult {
    let mut rig = Rig::new()?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    let previous = rig.record()?.ok_or("no record")?.active.id;
    name_release_in_codex(&rig.codex_config(), &rig.bash_for(&previous))?;

    // A record written before Codex directories were listed, when `~/.codex` was always used.
    let record = rig.home.join(".oxide").join("install.json");
    let mut doc: serde_json::Value = serde_json::from_str(&fs::read_to_string(&record)?)?;
    doc.as_object_mut()
        .and_then(|object| object.remove("codex_homes"))
        .ok_or("the record lists no Codex directories")?;
    fs::write(&record, serde_json::to_string_pretty(&doc)?)?;

    let moved = sibling(&rig, "codex-home")?;
    set_codex_home(&mut rig, &moved);
    rig.write_build("v2")?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure(
        rig.release_dir(&previous)
            .join("bin")
            .join("bash.exe")
            .is_file(),
        "the release ~/.codex still names was removed",
    )?;

    ensure_no_failure(&rig.uninstall(&Options::default()))?;
    ensure(
        !fs::read_to_string(rig.codex_config())?.contains("shell_path"),
        "uninstall left the shell selection in ~/.codex",
    )
}

#[test]
fn a_kept_release_is_removed_by_the_next_install_once_nothing_names_it() -> TestResult {
    let rig = Rig::new()?;
    let previous = keep_release_named_by_codex(&rig)?;

    fs::write(rig.codex_config(), "model = \"o3\"\n")?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure(
        !rig.release_dir(&previous).exists(),
        "the next install kept a release nothing names",
    )?;
    ensure(
        !rig.pending_file().exists(),
        "the pending list was not cleared",
    )
}

#[test]
fn a_kept_release_is_removed_by_uninstall_once_nothing_names_it() -> TestResult {
    let rig = Rig::new()?;
    let previous = keep_release_named_by_codex(&rig)?;
    let active = rig.record()?.ok_or("no record")?.active.id;

    ensure_no_failure(&rig.uninstall(&Options::default()))?;
    ensure(
        !rig.release_dir(&previous).exists(),
        "uninstall kept a release nothing names",
    )?;
    ensure(
        !rig.release_dir(&active).exists(),
        "uninstall kept the active release",
    )?;
    ensure(
        !rig.pending_file().exists(),
        "the pending list survived uninstall",
    )?;
    ensure(
        rig.record()?.is_none(),
        "the install record survived uninstall",
    )
}

#[test]
fn uninstall_without_a_record_keeps_a_hook_helper_it_cannot_prove_is_oxides() -> TestResult {
    let rig = Rig::new()?;
    let helper = rig.home.join(".oxide").join("bin").join("oxide-shell.exe");
    fs::create_dir_all(helper.parent().ok_or("no parent")?)?;
    fs::write(&helper, "someone else's shell helper")?;

    let summary = rig.uninstall(&Options::default());
    ensure_no_failure(&summary)?;
    ensure(
        fs::read_to_string(&helper)? == "someone else's shell helper",
        "an unrecognised oxide-shell.exe was removed",
    )?;
    ensure(summary.warnings > 0, "the kept helper was not reported")
}

#[test]
fn uninstall_without_a_record_removes_a_helper_that_a_pending_release_published() -> TestResult {
    let rig = Rig::new()?;
    let previous = keep_release_named_by_codex(&rig)?;
    let helper = rig.home.join(".oxide").join("bin").join("oxide-shell.exe");
    fs::remove_file(rig.home.join(".oxide").join("install.json"))?;
    fs::copy(
        rig.release_dir(&previous)
            .join("bin")
            .join("oxide-shell.exe"),
        &helper,
    )?;

    ensure_no_failure(&rig.uninstall(&Options::default()))?;
    ensure(
        !helper.exists(),
        "a helper that a pending release published was kept",
    )
}

#[test]
fn an_interrupted_codex_activation_is_rolled_back_in_its_own_codex_home() -> TestResult {
    let mut rig = Rig::new()?;
    let codex = sibling(&rig, "codex-home")?;
    fs::create_dir_all(&codex)?;
    fs::write(codex.join("config.toml"), "model = \"o3\"\n")?;
    set_codex_home(&mut rig, &codex);
    *rig.world.crash_env_set.borrow_mut() = Some(PATH.to_owned());
    crashes(|| rig.install(&Options::default()))?;
    *rig.world.crash_env_set.borrow_mut() = None;
    ensure(rig.journal_exists(), "the crash left no journal")?;
    ensure(
        fs::read_to_string(codex.join("config.toml"))? == "model = \"o3\"\n",
        "the crash changed the Codex configuration",
    )?;

    let moved = sibling(&rig, "codex-moved")?;
    set_codex_home(&mut rig, &moved);
    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure(
        fs::read_to_string(codex.join("config.toml"))? == "model = \"o3\"\n",
        "recovery did not restore the Codex configuration it had changed",
    )
}

#[test]
fn a_path_without_oxide_entries_is_left_untouched_by_uninstall() -> TestResult {
    let rig = Rig::new()?;
    ensure_no_failure(&rig.install(&Options::default()))?;
    let user_path = r"C:\a;;C:\b;";
    rig.world
        .user_env
        .borrow_mut()
        .insert(PATH.to_owned(), user_path.to_owned());

    ensure_no_failure(&rig.uninstall(&Options::default()))?;
    ensure(
        rig.env().get(PATH).map(String::as_str) == Some(user_path),
        "uninstall rewrote a Path that names no Oxide entry",
    )
}

#[test]
fn interrupted_upgrade_keeps_user_settings_tools_and_logs_intact() -> TestResult {
    let rig = Rig::new()?;
    let bystanders = Bystanders::plant(&rig)?;
    fs::create_dir_all(rig.settings().parent().ok_or("no parent")?)?;
    fs::write(rig.settings(), USER_SETTINGS)?;
    rig.world.claude.set(AgentMode::Supported);
    ensure_no_failure(&rig.install(&Options::default()))?;
    let settings = fs::read(rig.settings())?;
    let previous = rig.record()?.ok_or("no record")?.active.id;

    rig.write_build("v2")?;
    rig.world.crash_on_verify.set(true);
    crashes(|| rig.install(&Options::default()))?;
    rig.world.crash_on_verify.set(false);
    ensure(
        fs::read(rig.settings())? == settings,
        "an interrupted staging changed the Claude settings",
    )?;
    ensure(
        rig.release_dir(&previous)
            .join("bin")
            .join("bash.exe")
            .is_file(),
        "the previous release is unusable after the interruption",
    )?;
    bystanders.ensure_intact(&rig)?;

    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure_user_claude_settings(&rig)?;
    bystanders.ensure_intact(&rig)?;

    ensure_no_failure(&rig.uninstall(&Options::default()))?;
    ensure_user_claude_settings(&rig)?;
    ensure(
        !fs::read_to_string(rig.settings())?.contains(HOOK),
        "the Oxide hook survived uninstall",
    )?;
    bystanders.ensure_intact(&rig)
}

#[test]
fn crash_during_activation_keeps_user_settings_tools_and_logs_intact() -> TestResult {
    let rig = Rig::new()?;
    let bystanders = Bystanders::plant(&rig)?;
    fs::create_dir_all(rig.settings().parent().ok_or("no parent")?)?;
    fs::write(rig.settings(), USER_SETTINGS)?;
    rig.world.claude.set(AgentMode::Supported);
    ensure_no_failure(&rig.install(&Options::default()))?;

    rig.write_build("v2")?;
    *rig.world.crash_env_set.borrow_mut() = Some(PATH.to_owned());
    crashes(|| rig.install(&Options::default()))?;
    *rig.world.crash_env_set.borrow_mut() = None;
    ensure_user_claude_settings(&rig)?;
    bystanders.ensure_intact(&rig)?;

    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure_user_claude_settings(&rig)?;
    bystanders.ensure_intact(&rig)?;

    ensure_no_failure(&rig.uninstall(&Options::default()))?;
    ensure_user_claude_settings(&rig)?;
    bystanders.ensure_intact(&rig)
}

#[test]
fn failed_activation_restores_user_settings_byte_for_byte() -> TestResult {
    let rig = Rig::new()?;
    let bystanders = Bystanders::plant(&rig)?;
    fs::create_dir_all(rig.settings().parent().ok_or("no parent")?)?;
    fs::write(rig.settings(), USER_SETTINGS)?;
    rig.world.claude.set(AgentMode::Supported);

    *rig.world.fail_env_set.borrow_mut() = Some(PATH.to_owned());
    let failed = rig.install(&Options::default());
    *rig.world.fail_env_set.borrow_mut() = None;

    ensure_failed_at(&failed, "user-env")?;
    ensure(
        fs::read(rig.settings())? == USER_SETTINGS.as_bytes(),
        "the rollback did not restore the user's settings byte for byte",
    )?;
    ensure(rig.record()?.is_none(), "a record survived the rollback")?;
    ensure(!rig.journal_exists(), "the journal survived a rollback")?;
    bystanders.ensure_intact(&rig)
}

#[test]
fn failed_record_write_during_upgrade_restores_the_previous_install() -> TestResult {
    let rig = Rig::new()?;
    let bystanders = Bystanders::plant(&rig)?;
    fs::create_dir_all(rig.settings().parent().ok_or("no parent")?)?;
    fs::write(rig.settings(), USER_SETTINGS)?;
    rig.world.claude.set(AgentMode::Supported);
    ensure_no_failure(&rig.install(&Options::default()))?;
    let settings = fs::read(rig.settings())?;
    let record_bytes = fs::read(rig.home.join(".oxide").join("install.json"))?;
    let releases = rig.home.join(".oxide").join("releases");
    let releases_before = tree(&releases)?;

    rig.write_build("v2")?;
    *rig.state.fail_writes.borrow_mut() = Some("install.json".to_owned());
    let failed = rig.install(&Options::default());
    *rig.state.fail_writes.borrow_mut() = None;

    ensure_failed_at(&failed, "record-install")?;
    ensure(
        fs::read(rig.home.join(".oxide").join("install.json"))? == record_bytes,
        "the previous install record changed",
    )?;
    ensure(
        tree(&releases)? == releases_before,
        "the candidate release survived the rollback",
    )?;
    ensure(
        fs::read(rig.settings())? == settings,
        "the Claude settings changed during a rolled-back upgrade",
    )?;
    // The rollback restores the record through the same store, which still refuses the write,
    // so it cannot finish. It keeps the journal for the next run, as documented in transaction.rs.
    ensure(
        rig.journal_exists(),
        "an unfinished rollback did not keep its journal for retry",
    )?;
    bystanders.ensure_intact(&rig)?;

    // Once the fault clears, the next run's recovery completes the rollback before it installs.
    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure(!rig.journal_exists(), "the journal survived the retry")?;
    ensure(
        fs::read(rig.settings())? == settings,
        "the retry changed the Claude settings",
    )?;
    ensure_user_claude_settings(&rig)?;
    bystanders.ensure_intact(&rig)
}

#[test]
fn legacy_migration_strips_the_retired_codex_hook_and_keeps_the_user_hook() -> TestResult {
    let rig = Rig::new()?;
    let bystanders = Bystanders::plant(&rig)?;
    fs::create_dir_all(rig.codex_hooks().parent().ok_or("no parent")?)?;
    fs::write(rig.codex_hooks(), CODEX_HOOKS)?;

    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure_user_codex_hooks(&rig)?;
    bystanders.ensure_intact(&rig)?;

    ensure_no_failure(&rig.uninstall(&Options::default()))?;
    ensure_user_codex_hooks(&rig)?;
    bystanders.ensure_intact(&rig)
}

#[test]
fn a_failed_legacy_hook_rewrite_is_a_warning_and_leaves_the_file_unchanged() -> TestResult {
    let rig = Rig::new()?;
    let bystanders = Bystanders::plant(&rig)?;
    fs::create_dir_all(rig.codex_hooks().parent().ok_or("no parent")?)?;
    fs::write(rig.codex_hooks(), CODEX_HOOKS)?;

    *rig.state.fail_writes.borrow_mut() = Some("hooks.json".to_owned());
    let summary = rig.install(&Options::default());
    *rig.state.fail_writes.borrow_mut() = None;

    ensure_no_failure(&summary)?;
    ensure(
        summary.warnings > 0,
        "the failed hook rewrite was not reported",
    )?;
    ensure(
        fs::read(rig.codex_hooks())? == CODEX_HOOKS.as_bytes(),
        "a failed hook rewrite changed the Codex hooks file",
    )?;
    bystanders.ensure_intact(&rig)?;

    ensure_no_failure(&rig.install(&Options::default()))?;
    ensure_user_codex_hooks(&rig)?;
    bystanders.ensure_intact(&rig)
}
