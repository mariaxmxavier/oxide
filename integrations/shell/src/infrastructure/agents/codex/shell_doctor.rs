//! `oxide-shell doctor codex`: checks, and with `--fix` repairs, the wiring that lets stock
//! Codex run Oxide bash without a fork.
//!
//! Checks: the active release has `bash.exe`; `~/.oxide/bin/codex.exe` is the current PATH
//! shim; the user PATH puts `~/.oxide/bin` before the directory of the real Codex; the Codex
//! config registers the `oxide-bash` MCP server; and no stale Oxide-owned `[windows]
//! shell_path` remains (stock Codex does not read it); and the user `CODEX_HOME` is set, so
//! Codex session discovery works from any Oxide bash process (`--fix` sets it to the profile's
//! `.codex` when it is unset).

pub(crate) mod lock;
mod user_path;

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use toml_edit::{DocumentMut, Item};

use self::lock::DoctorLock;
pub(crate) use self::user_path::same_path;
pub use self::user_path::{CodexHomeStore, PathStore, UserCodexHome, UserEnvironmentPath};
use self::user_path::{entries, expand, normalize, with_front};

/// Name of the MCP server registered in Codex `config.toml`.
pub const MCP_SERVER: &str = "oxide-bash";
/// Tool timeout registered for the MCP server, in seconds.
pub const MCP_TIMEOUT_SEC: i64 = 660;
/// Codex launcher names, any of which marks a directory as holding the real Codex.
const CODEX_LAUNCHERS: [&str; 3] = ["codex.cmd", "codex.exe", "codex.ps1"];
/// File name of the PATH shim inside `~/.oxide/bin`.
const SHIM: &str = "codex.exe";
/// File name of the shim inside an Oxide release, copied to `SHIM` by `--fix`.
const SHIM_SOURCE: &str = "oxide-codex.exe";
/// File name of this executable inside `~/.oxide/bin`; the MCP server command.
const SHELL_BINARY: &str = "oxide-shell.exe";

/// Outcome of one check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The check passes.
    Ok,
    /// The check failed and `--fix` repaired it.
    Fixed,
    /// The check fails.
    Drift,
}

impl Status {
    const fn word(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Fixed => "fixed",
            Self::Drift => "drift",
        }
    }
}

/// One named check and its result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// Stable identifier, used in JSON output and drift reports.
    pub id: &'static str,
    /// Result of the check.
    pub status: Status,
    /// Human-readable detail.
    pub detail: String,
}

/// Directories the doctor works in. Tests point both at temporary directories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    /// `~/.oxide`.
    pub oxide_home: PathBuf,
    /// Codex home holding `config.toml`.
    pub codex_home: PathBuf,
    /// `%USERPROFILE%\.codex`: the value `--fix` gives the user `CODEX_HOME` when it is unset.
    pub profile_codex: PathBuf,
}

/// Full result of one doctor run.
#[derive(Debug, Clone)]
pub struct Report {
    /// Active Oxide `bash.exe`, when the manifest names an active release.
    pub bash: Option<PathBuf>,
    /// Every check, in the order they ran.
    pub checks: Vec<Check>,
}

impl Report {
    /// Overall status: drift if any check drifted, else fixed if any was fixed, else ok.
    #[must_use]
    pub fn overall(&self) -> Status {
        if self.checks.iter().any(|c| c.status == Status::Drift) {
            Status::Drift
        } else if self.checks.iter().any(|c| c.status == Status::Fixed) {
            Status::Fixed
        } else {
            Status::Ok
        }
    }

    /// Process exit code: 1 when drift remains, else 0.
    #[must_use]
    pub fn exit_code(&self) -> i32 {
        i32::from(self.overall() == Status::Drift)
    }

    /// The one human line printed on stderr.
    #[must_use]
    pub fn human_line(&self) -> String {
        let shell = self.bash.as_ref().map_or_else(
            || "<no active release>".to_owned(),
            |p| p.display().to_string(),
        );
        let state = match self.overall() {
            Status::Ok => "ok".to_owned(),
            Status::Fixed => "fixed".to_owned(),
            Status::Drift => {
                let problems: Vec<String> = self
                    .checks
                    .iter()
                    .filter(|c| c.status == Status::Drift)
                    .map(|c| format!("{}: {}", c.id, c.detail))
                    .collect();
                format!("drift: {}", problems.join("; "))
            }
        };
        format!("oxide: codex shell -> {shell} via PATH shim + MCP oxide-bash ({state})")
    }

    /// The JSON object printed on stdout.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let checks: Vec<Value> = self
            .checks
            .iter()
            .map(|c| json!({"id": c.id, "status": c.status.word(), "detail": c.detail}))
            .collect();
        json!({
            "ok": self.overall() != Status::Drift,
            "status": self.overall().word(),
            "codex_shell": self.bash.as_ref().map(|p| p.display().to_string()),
            "checks": checks,
            "line": self.human_line(),
        })
    }
}

/// Runs every check. With `fix`, repairs what it can through `store` and the config file.
#[must_use]
pub fn run(
    paths: &Paths,
    fix: bool,
    store: &dyn PathStore,
    codex_home: &dyn CodexHomeStore,
) -> Report {
    // Only one `--fix` at a time: concurrent SessionStart hooks would otherwise race on
    // config.toml and the user PATH. When the lock is busy, report drift instead of fixing.
    let mut checks = Vec::new();
    let lock: Option<DoctorLock> = if fix {
        match DoctorLock::acquire(&paths.oxide_home) {
            Ok(guard) => Some(guard),
            Err(error) => {
                checks.push(drift("doctor-lock", format!("not fixing: {error}")));
                None
            }
        }
    } else {
        None
    };
    let fix = fix && lock.is_some();
    let oxide_bin = paths.oxide_home.join("bin");
    let manifest = fs::read_to_string(paths.oxide_home.join("install.json")).ok();
    let release_bin = manifest
        .as_deref()
        .and_then(|text| active_release_bin(text, &paths.oxide_home));
    let bash = release_bin.as_ref().map(|bin| bin.join("bash.exe"));

    checks.push(check_active_bash(bash.as_deref()));
    checks.push(check_shim(&oxide_bin, release_bin.as_deref(), fix));
    checks.push(check_path_order(&oxide_bin, store, fix));
    checks.push(check_mcp(paths, fix));
    checks.push(check_stale_shell_path(paths, release_bin.as_deref(), fix));
    checks.push(check_codex_home(&paths.profile_codex, codex_home, fix));
    drop(lock);
    Report { bash, checks }
}

/// Returns the active release's `bash.exe` when it exists, reading `install.json` under
/// `oxide_home` on every call.
#[must_use]
pub fn active_bash(oxide_home: &Path) -> Option<PathBuf> {
    let manifest = fs::read_to_string(oxide_home.join("install.json")).ok()?;
    let bash = active_release_bin(&manifest, oxide_home)?.join("bash.exe");
    bash.is_file().then_some(bash)
}

/// Maps `install.json` to the `bin` directory of its active release.
fn active_release_bin(manifest: &str, oxide_home: &Path) -> Option<PathBuf> {
    let value: Value = serde_json::from_str(manifest).ok()?;
    let id = value.pointer("/active/id")?.as_str()?;
    let valid = !id.is_empty() && id != ".." && !id.contains(['/', '\\', ':']);
    valid.then(|| oxide_home.join("releases").join(id).join("bin"))
}

fn check_active_bash(bash: Option<&Path>) -> Check {
    match bash {
        Some(path) if path.is_file() => ok("active-bash", path.display().to_string()),
        Some(path) => drift("active-bash", format!("missing {}", path.display())),
        None => drift(
            "active-bash",
            "no active Oxide release in install.json".into(),
        ),
    }
}

fn check_shim(oxide_bin: &Path, release_bin: Option<&Path>, fix: bool) -> Check {
    let shim = oxide_bin.join(SHIM);
    let source = release_bin
        .map(|bin| bin.join(SHIM_SOURCE))
        .filter(|path| path.is_file());
    let current = shim.is_file() && source.as_ref().is_none_or(|src| files_equal(&shim, src));
    if current {
        return ok("codex-shim", shim.display().to_string());
    }
    let problem = if shim.is_file() {
        format!("stale {} (differs from release)", shim.display())
    } else {
        format!("missing {}", shim.display())
    };
    match source {
        Some(src) if fix => match copy_shim(&src, &shim) {
            Ok(()) => fixed("codex-shim", format!("copied {}", src.display())),
            Err(error) => drift("codex-shim", format!("{problem}; copy failed: {error}")),
        },
        Some(_) => drift("codex-shim", problem),
        None => drift(
            "codex-shim",
            format!("{problem}; no {SHIM_SOURCE} in the active release"),
        ),
    }
}

fn copy_shim(source: &Path, shim: &Path) -> io::Result<()> {
    if let Some(parent) = shim.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(source, shim).map(|_| ())
}

fn files_equal(left: &Path, right: &Path) -> bool {
    match (fs::read(left), fs::read(right)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn check_path_order(oxide_bin: &Path, store: &dyn PathStore, fix: bool) -> Check {
    let Some(value) = store.read() else {
        return drift("path-order", "cannot read the user PATH".into());
    };
    let dirs: Vec<PathBuf> = entries(&value).iter().map(|e| expand(e)).collect();
    let oxide_index = dirs.iter().position(|dir| same_path(dir, oxide_bin));
    let codex_index = dirs
        .iter()
        .position(|dir| !same_path(dir, oxide_bin) && has_codex_launcher(dir));
    let problem = match (oxide_index, codex_index) {
        (Some(oxide), Some(codex)) if oxide < codex => {
            return ok("path-order", oxide_bin.display().to_string());
        }
        (_, None) => {
            return drift("path-order", "no codex launcher on the user PATH".into());
        }
        (None, Some(_)) => format!("{} missing from the user PATH", oxide_bin.display()),
        (Some(_), Some(_)) => format!("{} comes after the real codex", oxide_bin.display()),
    };
    if fix && store.write(&with_front(&value, oxide_bin)) {
        return fixed("path-order", format!("{problem}; moved to the front"));
    }
    drift("path-order", problem)
}

fn has_codex_launcher(dir: &Path) -> bool {
    CODEX_LAUNCHERS.iter().any(|name| dir.join(name).is_file())
}

fn check_mcp(paths: &Paths, fix: bool) -> Check {
    let config = paths.codex_home.join("config.toml");
    let text = match fs::read_to_string(&config) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            return drift(
                "mcp-registration",
                format!("cannot read {}: {error}", config.display()),
            );
        }
    };
    let mut doc: DocumentMut = match text.parse() {
        Ok(doc) => doc,
        Err(error) => {
            return drift(
                "mcp-registration",
                format!("config.toml does not parse: {error}"),
            );
        }
    };
    let shell = paths.oxide_home.join("bin").join(SHELL_BINARY);
    let problems = mcp_problems(&doc, &shell);
    if problems.is_empty() {
        return ok("mcp-registration", MCP_SERVER.into());
    }
    let problem = problems.join(", ");
    if !fix {
        return drift("mcp-registration", problem);
    }
    if set_mcp(&mut doc, &shell).is_none() {
        return drift(
            "mcp-registration",
            format!("{problem}; [mcp_servers] is not a table"),
        );
    }
    match write_config(&config, &doc.to_string()) {
        Ok(()) => fixed("mcp-registration", format!("registered {MCP_SERVER}")),
        Err(error) => drift(
            "mcp-registration",
            format!("{problem}; write failed: {error}"),
        ),
    }
}

fn mcp_problems(doc: &DocumentMut, shell: &Path) -> Vec<String> {
    let server = doc
        .get("mcp_servers")
        .and_then(Item::as_table)
        .and_then(|servers| servers.get(MCP_SERVER))
        .and_then(Item::as_table);
    let Some(server) = server else {
        return vec![format!("missing [mcp_servers.{MCP_SERVER}]")];
    };
    let mut problems = Vec::new();
    let command_ok = server
        .get("command")
        .and_then(Item::as_str)
        .is_some_and(|command| same_path(Path::new(command), shell));
    if !command_ok {
        problems.push(format!("command is not {}", shell.display()));
    }
    let args: Option<Vec<&str>> = server
        .get("args")
        .and_then(Item::as_array)
        .map(|array| array.iter().filter_map(toml_edit::Value::as_str).collect());
    if args != Some(vec!["mcp"]) {
        problems.push("args is not [\"mcp\"]".into());
    }
    if server.get("tool_timeout_sec").and_then(Item::as_integer) != Some(MCP_TIMEOUT_SEC) {
        problems.push(format!("tool_timeout_sec is not {MCP_TIMEOUT_SEC}"));
    }
    problems
}

fn set_mcp(doc: &mut DocumentMut, shell: &Path) -> Option<()> {
    let servers = doc
        .as_table_mut()
        .entry("mcp_servers")
        .or_insert(toml_edit::table())
        .as_table_mut()?;
    servers.set_implicit(true);
    let server = servers
        .entry(MCP_SERVER)
        .or_insert(toml_edit::table())
        .as_table_mut()?;
    server["command"] = toml_edit::value(shell.to_string_lossy().into_owned());
    let mut args = toml_edit::Array::new();
    args.push("mcp");
    server["args"] = toml_edit::value(args);
    server["tool_timeout_sec"] = toml_edit::value(MCP_TIMEOUT_SEC);
    Some(())
}

fn check_stale_shell_path(paths: &Paths, release_bin: Option<&Path>, fix: bool) -> Check {
    const ID: &str = "stale-shell-path";
    let config = paths.codex_home.join("config.toml");
    let Ok(text) = fs::read_to_string(&config) else {
        return ok(ID, "no config.toml".into());
    };
    let Ok(mut doc) = text.parse::<DocumentMut>() else {
        return ok(ID, "skipped: config.toml does not parse".into());
    };
    let Some(path) = doc
        .get("windows")
        .and_then(Item::as_table)
        .and_then(|windows| windows.get("shell_path"))
        .and_then(Item::as_str)
        .map(str::to_owned)
    else {
        return ok(ID, "no [windows] shell_path".into());
    };
    let normalized = normalize(Path::new(&path));
    let owned = normalized.contains("\\.oxide\\releases\\");
    let active = release_bin.is_some_and(|bin| normalized.starts_with(&normalize(bin)));
    if !owned || active {
        return ok(ID, "no stale Oxide shell_path".into());
    }
    let problem = format!("[windows] shell_path points at a non-active Oxide release: {path}");
    if !fix {
        return drift(ID, problem);
    }
    if let Some(windows) = doc.get_mut("windows").and_then(Item::as_table_mut) {
        windows.remove("shell_path");
        if windows.is_empty() {
            doc.remove("windows");
        }
    }
    match write_config(&config, &doc.to_string()) {
        Ok(()) => fixed(ID, "removed stale [windows] shell_path".into()),
        Err(error) => drift(ID, format!("{problem}; write failed: {error}")),
    }
}

/// The user `CODEX_HOME` must be set so that Oxide bash processes can find Codex's home.
/// A value already set is kept as written; when it is unset, `--fix` sets it to `profile`.
fn check_codex_home(profile: &Path, store: &dyn CodexHomeStore, fix: bool) -> Check {
    const ID: &str = "codex-home";
    if let Some(value) = store.read() {
        return ok(ID, format!("CODEX_HOME={value}"));
    }
    let problem = format!(
        "user CODEX_HOME is not set; Oxide bash needs it to find {}",
        profile.display()
    );
    if !fix {
        return drift(ID, problem);
    }
    if store.write(&profile.display().to_string()) {
        return fixed(ID, format!("set user CODEX_HOME to {}", profile.display()));
    }
    drift(ID, format!("{problem}; write failed"))
}

/// Writes `config.toml` atomically (temp file in the same directory, then rename), keeping a
/// `.bak` copy of the previous file. A reader never sees a half-written config.
fn write_config(config: &Path, text: &str) -> io::Result<()> {
    if let Some(parent) = config.parent() {
        fs::create_dir_all(parent)?;
    }
    if config.is_file() {
        fs::copy(config, config.with_extension("toml.bak"))?;
    }
    let temp = config.with_extension(format!("toml.{}.tmp", std::process::id()));
    let written = File::create(&temp).and_then(|mut file| {
        file.write_all(text.as_bytes())?;
        file.sync_all()
    });
    if let Err(error) = written {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    fs::rename(&temp, config).inspect_err(|_| {
        let _ = fs::remove_file(&temp);
    })
}

fn ok(id: &'static str, detail: String) -> Check {
    Check {
        id,
        status: Status::Ok,
        detail,
    }
}

fn fixed(id: &'static str, detail: String) -> Check {
    Check {
        id,
        status: Status::Fixed,
        detail,
    }
}

fn drift(id: &'static str, detail: String) -> Check {
    Check {
        id,
        status: Status::Drift,
        detail,
    }
}

#[cfg(test)]
#[path = "../../../../tests/infrastructure/agents/codex/shell_doctor/mod.rs"]
mod tests;
