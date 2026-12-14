//! Oxide launch and trace support for upstream Brush.

pub mod tools;

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Runs the sibling Brush engine and records invocation start and exit events.
#[must_use]
pub fn run(sh_mode: bool) -> i32 {
    let executable = match std::env::current_exe() {
        Ok(executable) => executable,
        Err(error) => {
            eprintln!("oxide bash: cannot locate runtime: {error}");
            return 127;
        }
    };
    let engine = executable.with_file_name("oxide-brush-engine.exe");
    let trace_path = std::env::var_os("OXIDE_TRACE_PATH")
        .filter(|value| !value.is_empty())
        .map(|path| trace_path(Path::new(&path)));
    let pid = std::process::id();
    trace_event(trace_path.as_deref(), "start", pid, None);

    let mut command = Command::new(engine);
    if sh_mode {
        command.arg("--sh");
    }
    let exit_code = match command.args(std::env::args_os().skip(1)).status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(error) => {
            eprintln!("oxide: cannot start Brush: {error}");
            127
        }
    };
    trace_event(trace_path.as_deref(), "exit", pid, Some(exit_code));
    exit_code
}

/// Version of the JSONL trace record schema written by this crate.
pub const TRACE_SCHEMA_VERSION: u64 = 1;

/// Builds one trace record. The default policy records only the fields listed here:
/// command-line arguments, environment values and working directories are never included.
fn trace_record(event: &str, pid: u32, exit_code: Option<i32>, ts: &str) -> serde_json::Value {
    let mut record = serde_json::json!({
        "schema_version": TRACE_SCHEMA_VERSION,
        "ts": ts,
        "component": "oxide-runtime",
        "event": event,
        "pid": pid,
    });
    if let Some(exit_code) = exit_code {
        record["exit_code"] = serde_json::json!(exit_code);
    }
    record
}

fn trace_event(path: Option<&Path>, event: &str, pid: u32, exit_code: Option<i32>) {
    let Some(path) = path else {
        return;
    };
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        let _ = fs::create_dir_all(parent);
    }
    let record = trace_record(event, pid, exit_code, &timestamp());
    let Ok(mut line) = serde_json::to_vec(&record) else {
        return;
    };
    line.push(b'\n');
    // Windows requires read or write access in addition to append for file locking.
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .read(true)
        .append(true)
        .open(path)
        && file.lock().is_ok()
    {
        let _ = file.write_all(&line);
    }
}

fn trace_path(flat_path: &Path) -> PathBuf {
    let session = std::env::var("CLAUDE_CODE_SESSION_ID")
        .ok()
        .filter(|value| !value.is_empty())
        .map(|value| ("claude", value))
        .or_else(|| {
            std::env::var("CODEX_SESSION_ID")
                .ok()
                .filter(|value| !value.is_empty())
                .map(|value| ("codex", value))
        })
        .or_else(|| {
            std::env::var("OXIDE_PARENT_SESSION_ID")
                .ok()
                .filter(|value| !value.is_empty())
                .map(|value| ("agent", value))
        });
    let mut chain = std::env::var("OXIDE_AGENT_PATH").ok();
    if let Some(("codex", session_id)) = session.as_ref().map(|(agent, id)| (*agent, id.as_str()))
        && let Ok(thread_id) = std::env::var("CODEX_THREAD_ID")
        && !thread_id.is_empty()
        && thread_id != session_id
    {
        let path = chain.get_or_insert_with(String::new);
        path.push_str(if path.is_empty() { "" } else { "/" });
        path.push_str(&thread_id);
    }
    session_trace_path(
        flat_path,
        session.as_ref().map(|(agent, id)| (*agent, id.as_str())),
        chain.as_deref(),
    )
}

fn session_trace_path(
    flat_path: &Path,
    session: Option<(&str, &str)>,
    chain: Option<&str>,
) -> PathBuf {
    let Some((agent, session)) = session else {
        return flat_path.to_path_buf();
    };
    let Some(logs) = flat_path
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
    else {
        return flat_path.to_path_buf();
    };
    let mut session_dir = logs
        .join("sessions")
        .join(agent)
        .join(sanitize_segment(session));
    if let Some(chain) = chain {
        for segment in chain.split('/').filter_map(sanitize_optional_segment) {
            session_dir = session_dir.join("agents").join(segment);
        }
    }
    session_dir
        .join("shell")
        .join("oxide")
        .join("invocations.jsonl")
}

fn sanitize_segment(value: &str) -> String {
    sanitize_optional_segment(value).unwrap_or_else(|| "unknown".to_owned())
}

fn sanitize_optional_segment(value: &str) -> Option<String> {
    let segment: String = value
        .chars()
        .take(128)
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-') {
                character
            } else {
                '_'
            }
        })
        .collect();
    if segment.is_empty() || segment.chars().all(|character| character == '.') {
        None
    } else {
        Some(segment)
    }
}

fn timestamp() -> String {
    let duration = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    format!("{}.{:03}Z", duration.as_secs(), duration.subsec_millis())
}

/// Utilities whose operands are file names, so POSIX-style paths in them are translated.
const PATH_UTILITIES: &[&str] = &[
    "base32",
    "base64",
    "basename",
    "basenc",
    "cat",
    "cksum",
    "b2sum",
    "md5sum",
    "sha1sum",
    "sha224sum",
    "sha256sum",
    "sha384sum",
    "sha512sum",
    "comm",
    "cp",
    "csplit",
    "cut",
    "dd",
    "df",
    "dir",
    "dirname",
    "du",
    "expand",
    "find",
    "fmt",
    "fold",
    "head",
    "join",
    "link",
    "ln",
    "ls",
    "mkdir",
    "mktemp",
    "more",
    "mv",
    "nl",
    "od",
    "paste",
    "pr",
    "ptx",
    "readlink",
    "realpath",
    "rm",
    "rmdir",
    "shred",
    "shuf",
    "sort",
    "split",
    "sum",
    "tac",
    "tail",
    "tee",
    "test",
    "touch",
    "truncate",
    "tsort",
    "unexpand",
    "uniq",
    "unlink",
    "vdir",
    "wc",
    "xargs",
];

/// Utilities that mix patterns or scripts with file operands: only operands that name an existing
/// file after translation are translated, so a pattern such as `/tmp/x` is left alone.
const MIXED_UTILITIES: &[&str] = &["grep", "sed", "awk", "diff", "chmod"];

/// Whether the bundled utility `name` takes file operands mixed with patterns or scripts.
#[must_use]
pub fn takes_mixed_operands(name: &str) -> bool {
    MIXED_UTILITIES.contains(&name)
}

/// Translates a POSIX-style operand only when the translated path exists and the original does not.
#[must_use]
pub fn native_operand_if_file(arg: &std::ffi::OsStr) -> std::ffi::OsString {
    let translated = native_operand(arg);
    if translated != arg && !Path::new(arg).exists() && Path::new(&translated).exists() {
        translated
    } else {
        arg.to_os_string()
    }
}

/// Whether the bundled utility `name` takes file names as operands.
#[must_use]
pub fn takes_paths(name: &str) -> bool {
    PATH_UTILITIES.contains(&name)
}

/// Translates a POSIX-style operand (`/c/x`, `/tmp/x`) to its Windows path; others pass through.
#[must_use]
pub fn native_operand(arg: &std::ffi::OsStr) -> std::ffi::OsString {
    brush_core::sys::fs::translate_posix_path(std::path::Path::new(arg))
        .map_or_else(|| arg.to_os_string(), PathBuf::into_os_string)
}

/// The utilities bundled with Oxide: uutils coreutils plus GNU-compatible `find` and `xargs`.
#[must_use]
pub fn bundled_commands() -> std::collections::HashMap<String, fn(Vec<std::ffi::OsString>) -> i32> {
    let mut commands = brush_coreutils_builtins::bundled_commands();
    commands.insert(
        "find".to_string(),
        find as fn(Vec<std::ffi::OsString>) -> i32,
    );
    commands.insert(
        "xargs".to_string(),
        xargs as fn(Vec<std::ffi::OsString>) -> i32,
    );
    for (name, command) in tools::commands() {
        commands.insert(name.to_string(), command);
    }
    commands
}

fn texts(args: &[std::ffi::OsString]) -> Vec<String> {
    args.iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "signature fixed by the bundled-command table"
)]
fn find(args: Vec<std::ffi::OsString>) -> i32 {
    let owned = texts(&args);
    let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
    findutils::find::find_main(&refs, &findutils::find::StandardDependencies::new())
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "signature fixed by the bundled-command table"
)]
fn xargs(args: Vec<std::ffi::OsString>) -> i32 {
    let owned = texts(&args);
    let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
    findutils::xargs::xargs_main(&refs)
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::{TRACE_SCHEMA_VERSION, session_trace_path, trace_event, trace_record};

    type TestResult = Result<(), Box<dyn Error>>;

    struct UnitRoot(PathBuf);

    impl UnitRoot {
        fn new() -> std::io::Result<Self> {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "oxide-runtime-unit-{}-{}-{nonce}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path)?;
            Ok(Self(path))
        }
    }

    impl Drop for UnitRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn trace_records_are_versioned_and_expose_only_allowlisted_fields() -> TestResult {
        let start = trace_record("start", 42, None, "1.000Z");
        assert_eq!(start["schema_version"], TRACE_SCHEMA_VERSION);
        assert_eq!(TRACE_SCHEMA_VERSION, 1);
        let mut keys: Vec<_> = start
            .as_object()
            .ok_or("record is not an object")?
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, ["component", "event", "pid", "schema_version", "ts"]);

        let exit = trace_record("exit", 42, Some(7), "2.000Z");
        assert_eq!(exit["exit_code"], 7);
        assert_eq!(exit.as_object().map(serde_json::Map::len), Some(6));
        Ok(())
    }

    #[test]
    fn trace_appends_after_historical_records_and_keeps_each_line_whole() -> TestResult {
        let root = UnitRoot::new()?;
        let trace = root.0.join("logs").join("invocations.jsonl");
        fs::create_dir_all(trace.parent().ok_or("trace has no parent")?)?;
        let historical = "{\"schema_version\":1,\"event\":\"legacy\"}\n";
        fs::write(&trace, historical)?;

        trace_event(Some(&trace), "start", 7, None);
        trace_event(Some(&trace), "exit", 7, Some(0));

        let contents = fs::read_to_string(&trace)?;
        assert!(contents.starts_with(historical));
        let events: Vec<_> = contents
            .lines()
            .map(serde_json::from_str::<serde_json::Value>)
            .collect::<Result<_, _>>()?;
        assert_eq!(events.len(), 3);
        assert_eq!(events[0]["event"], "legacy");
        assert_eq!(events[1]["event"], "start");
        assert_eq!(events[2]["exit_code"], 0);
        Ok(())
    }

    #[test]
    fn trace_failure_is_silent_and_never_creates_a_file() -> TestResult {
        let root = UnitRoot::new()?;
        // The parent is a regular file, so the trace directory cannot be created.
        let blocker = root.0.join("blocker.txt");
        fs::write(&blocker, b"not a directory")?;
        let trace = blocker.join("invocations.jsonl");

        trace_event(Some(&trace), "start", 1, None);

        assert!(!trace.exists());
        assert_eq!(fs::read(&blocker)?, b"not a directory");
        Ok(())
    }

    #[test]
    fn disabled_trace_writes_nothing() -> TestResult {
        let root = UnitRoot::new()?;
        trace_event(None, "start", 1, None);
        assert_eq!(fs::read_dir(&root.0)?.count(), 0);
        Ok(())
    }

    #[test]
    fn session_traces_are_nested_under_agent_and_session() {
        let path = session_trace_path(
            Path::new("home/.oxide/logs/shell/oxide/invocations.jsonl"),
            Some(("claude", "session-1")),
            Some("child/grandchild"),
        );
        assert_eq!(
            path,
            Path::new(
                "home/.oxide/logs/sessions/claude/session-1/agents/child/agents/grandchild/shell/oxide/invocations.jsonl"
            )
        );
    }

    #[test]
    fn session_ids_and_agent_segments_cannot_escape_the_log_root() {
        let path = session_trace_path(
            Path::new("home/.oxide/logs/shell/oxide/invocations.jsonl"),
            Some(("codex", "../session")),
            Some("../../outside"),
        );
        assert_eq!(
            path,
            Path::new(
                "home/.oxide/logs/sessions/codex/.._session/agents/outside/shell/oxide/invocations.jsonl"
            )
        );
    }

    #[test]
    fn missing_session_keeps_the_flat_trace_path() {
        let flat = Path::new("home/.oxide/logs/shell/oxide/invocations.jsonl");
        assert_eq!(session_trace_path(flat, None, None), flat);
    }
}
