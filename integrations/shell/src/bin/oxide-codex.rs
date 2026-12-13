//! PATH shim for stock Codex on Windows.
//!
//! Installed as `~/.oxide/bin/codex.exe`, which sits first on the user PATH. It finds the real
//! `codex` further down PATH, prepends the active Oxide release `bin` directory (so that
//! `bash` resolves to Oxide bash), sets `OXIDE_CODEX_SHELL` to that `bash.exe`, and runs the
//! real Codex with inherited stdio, forwarding its exit code. It works with any Codex version
//! and never patches Codex itself.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

/// Environment variable that names the Oxide `bash.exe` for the child Codex process.
const SHELL_VARIABLE: &str = "OXIDE_CODEX_SHELL";
/// Environment variable that silences the one-line banner when set to `1`.
const QUIET_VARIABLE: &str = "OXIDE_QUIET";
/// Codex launcher names, in preference order, looked up in each PATH directory.
const CODEX_NAMES: [&str; 3] = ["codex.cmd", "codex.exe", "codex.ps1"];
/// Exit code when no real Codex launcher exists on PATH.
const EXIT_NOT_FOUND: i32 = 127;

fn main() {
    // The child's exit code is forwarded unchanged (full i32, including Windows NTSTATUS values).
    std::process::exit(run_shim());
}

fn run_shim() -> i32 {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let oxide_home = home_dir().join(".oxide");
    let oxide_bin = oxide_home.join("bin");
    let self_exe = env::current_exe().ok();
    let path_var = env::var_os("PATH").unwrap_or_default();

    let Some(program) = find_real_codex(&path_var, &oxide_bin, self_exe.as_deref()) else {
        eprintln!(
            "oxide-codex: no codex found on PATH outside {}",
            oxide_bin.display()
        );
        return EXIT_NOT_FOUND;
    };

    let Some(release_bin) = active_bin_dir(&oxide_home) else {
        eprintln!("oxide-codex: no active Oxide release; running codex without Oxide bash");
        return run(&program, &args, &path_var, None);
    };
    let bash = release_bin.join("bash.exe");
    if !quiet() {
        eprintln!(
            "oxide: codex shell -> {} (PATH shim; MCP oxide-bash)",
            bash.display()
        );
    }
    let Some(new_path) = prepend_path(&release_bin, &path_var) else {
        eprintln!("oxide-codex: cannot build PATH for codex");
        return 1;
    };
    run(&program, &args, &new_path, Some(&bash))
}

/// Starts the real Codex with inherited stdio and returns its exit code.
///
/// An npm-installed Codex is started as `node codex.js <args>` directly, so arguments reach
/// Codex without `cmd.exe` parsing. Other launchers keep their existing handling.
fn run(program: &Path, args: &[OsString], path: &OsStr, shell: Option<&Path>) -> i32 {
    let is_ext = |ext: &str| {
        program
            .extension()
            .is_some_and(|found| found.eq_ignore_ascii_case(ext))
    };
    let spawned = if let Some(launch) = npm_node_launch(program) {
        let mut command = Command::new(&launch.node);
        command.arg(&launch.script).args(args);
        command_env(&mut command, path, shell).status()
    } else if is_ext("ps1") {
        ps1_command(program, args).status()
    } else if is_ext("cmd") || is_ext("bat") {
        cmd_status(program, args, path, shell)
    } else {
        let mut command = Command::new(program);
        command.args(args);
        command_env(&mut command, path, shell).status()
    };
    match spawned {
        Ok(status) => status.code().unwrap_or(1),
        Err(error) => {
            eprintln!("oxide-codex: cannot start {}: {error}", program.display());
            1
        }
    }
}

/// Builds the `pwsh` (PowerShell 7) command that runs a `.ps1` Codex launcher.
fn ps1_command(program: &Path, args: &[OsString]) -> Command {
    let mut command = Command::new("pwsh");
    command
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(program)
        .args(args);
    command
}

/// Applies the PATH and the Oxide bash variable, with inherited stdio, to `command`.
fn command_env<'a>(
    command: &'a mut Command,
    path: &OsStr,
    shell: Option<&Path>,
) -> &'a mut Command {
    command
        .env("PATH", path)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    if let Some(shell) = shell {
        command.env(SHELL_VARIABLE, shell);
    }
    command
}

/// Runs a `.cmd`/`.bat` launcher through `cmd.exe /d /s /c "..."`, with the whole line passed
/// raw because `cmd.exe` does its own quote parsing (it does not honor backslash escapes).
///
/// An argument containing `"` is refused: once a `\"` appears, `cmd.exe` ends the quoted
/// section early, so a following `&` or `|` in that argument would run as a command. `%` and
/// `!` are refused because `cmd.exe` expands them, and CR, LF and NUL cannot be passed on a
/// command line. Other arguments are quoted with the MSVC rules, which only double trailing
/// backslashes here, and every special character stays inside the quotes.
#[cfg(windows)]
fn cmd_status(
    program: &Path,
    args: &[OsString],
    path: &OsStr,
    shell: Option<&Path>,
) -> std::io::Result<std::process::ExitStatus> {
    use std::os::windows::process::CommandExt;

    let mut line = quote_arg(&program.to_string_lossy());
    for arg in args {
        let text = arg.to_string_lossy();
        if text.contains(['"', '%', '!', '\r', '\n', '\0']) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("argument cannot be passed through cmd.exe safely: {text:?}"),
            ));
        }
        line.push(' ');
        line.push_str(&quote_arg(&text));
    }
    let mut command = Command::new("cmd.exe");
    command
        .arg("/d")
        .arg("/s")
        .arg("/c")
        .raw_arg(format!("\"{line}\""));
    command_env(&mut command, path, shell).status()
}

#[cfg(not(windows))]
fn cmd_status(
    program: &Path,
    args: &[OsString],
    path: &OsStr,
    shell: Option<&Path>,
) -> std::io::Result<std::process::ExitStatus> {
    let mut command = Command::new(program);
    command.args(args);
    command_env(&mut command, path, shell).status()
}

/// Node entry point of an npm-installed Codex: `node <script> <args>`.
#[derive(Debug, PartialEq, Eq)]
pub struct NodeLaunch {
    /// The `node.exe` beside the launcher, or the bare `node` name to resolve on PATH.
    pub node: PathBuf,
    /// `<launcher dir>\node_modules\@openai\codex\bin\codex.js`.
    pub script: PathBuf,
}

/// Detects the npm layout behind a `codex.cmd`, `codex.ps1` or extensionless launcher.
///
/// Returns `None` for native executables and when `codex.js` is not beside the launcher, so the
/// caller falls back to the launcher itself.
#[must_use]
pub fn npm_node_launch(program: &Path) -> Option<NodeLaunch> {
    let is_launcher = match program.extension() {
        None => true,
        Some(ext) => ext.eq_ignore_ascii_case("cmd") || ext.eq_ignore_ascii_case("ps1"),
    };
    if !is_launcher {
        return None;
    }
    let dir = program.parent()?;
    let script = dir
        .join("node_modules")
        .join("@openai")
        .join("codex")
        .join("bin")
        .join("codex.js");
    if !script.is_file() {
        return None;
    }
    let bundled = dir.join("node.exe");
    let node = if bundled.is_file() {
        bundled
    } else {
        PathBuf::from("node")
    };
    Some(NodeLaunch { node, script })
}

/// Quotes one argument for the MSVC C runtime: backslashes before a quote are doubled.
#[must_use]
pub fn quote_arg(arg: &str) -> String {
    let mut out = String::from("\"");
    let mut backslashes = 0_usize;
    for ch in arg.chars() {
        match ch {
            '\\' => backslashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.push_str(&"\\".repeat(backslashes));
                out.push(ch);
                backslashes = 0;
            }
        }
    }
    out.push_str(&"\\".repeat(backslashes * 2));
    out.push('"');
    out
}

/// Finds the first Codex launcher on `path_var` outside `oxide_bin` that is not this shim.
#[must_use]
pub fn find_real_codex(
    path_var: &OsStr,
    oxide_bin: &Path,
    self_exe: Option<&Path>,
) -> Option<PathBuf> {
    for dir in env::split_paths(path_var) {
        if dir.as_os_str().is_empty() || same_dir(&dir, oxide_bin) {
            continue;
        }
        for name in CODEX_NAMES {
            let candidate = dir.join(name);
            if !candidate.is_file() || is_same_file(&candidate, self_exe) {
                continue;
            }
            return Some(candidate);
        }
    }
    None
}

/// Returns `<oxide_home>/releases/<active.id>/bin` from `install.json`, when it is valid.
#[must_use]
pub fn active_bin_dir(oxide_home: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(oxide_home.join("install.json")).ok()?;
    active_release_bin(&text, oxide_home)
}

/// Parses an `install.json` manifest and maps its active release id to its `bin` directory.
///
/// The id is a single path component; anything containing a separator, or `..`, is rejected.
#[must_use]
pub fn active_release_bin(manifest: &str, oxide_home: &Path) -> Option<PathBuf> {
    let value: Value = serde_json::from_str(manifest).ok()?;
    let id = value.pointer("/active/id")?.as_str()?;
    let valid = !id.is_empty() && id != ".." && !id.contains(['/', '\\', ':']);
    if !valid {
        return None;
    }
    let bin = oxide_home.join("releases").join(id).join("bin");
    bin.join("bash.exe").is_file().then_some(bin)
}

/// Builds a PATH value with `front` first, dropping any later duplicate of it.
fn prepend_path(front: &Path, path_var: &OsStr) -> Option<OsString> {
    let mut entries = vec![front.to_path_buf()];
    entries.extend(env::split_paths(path_var).filter(|dir| !same_dir(dir, front)));
    env::join_paths(entries).ok()
}

fn quiet() -> bool {
    env::var(QUIET_VARIABLE).is_ok_and(|value| value.trim() == "1")
}

fn home_dir() -> PathBuf {
    env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map_or_default(PathBuf::from)
}

/// Compares two directories by their canonical location when both exist (so junctions, short
/// names and case differences resolve), and by normalized text otherwise.
fn same_dir(left: &Path, right: &Path) -> bool {
    match (fs::canonicalize(left), fs::canonicalize(right)) {
        (Ok(a), Ok(b)) => a == b,
        _ => normalize(left) == normalize(right),
    }
}

fn normalize(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

fn is_same_file(candidate: &Path, self_exe: Option<&Path>) -> bool {
    let Some(me) = self_exe else {
        return false;
    };
    match (fs::canonicalize(candidate), fs::canonicalize(me)) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn scratch(name: &str) -> Result<PathBuf, std::io::Error> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = env::temp_dir().join(format!("oxide-codex-{name}-{nanos}"));
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    #[test]
    fn skips_oxide_bin_and_prefers_cmd_launcher() -> TestResult {
        let root = scratch("skip")?;
        let oxide_bin = root.join("oxide").join("bin");
        let npm = root.join("npm");
        fs::create_dir_all(&oxide_bin)?;
        fs::create_dir_all(&npm)?;
        fs::write(oxide_bin.join("codex.exe"), b"shim")?;
        fs::write(npm.join("codex.exe"), b"exe")?;
        fs::write(npm.join("codex.cmd"), b"cmd")?;
        let path = env::join_paths([oxide_bin.clone(), npm.clone()])?;

        let found = find_real_codex(&path, &oxide_bin, None).ok_or("no real codex found")?;
        assert_eq!(found, npm.join("codex.cmd"));
        fs::remove_dir_all(&root).ok();
        Ok(())
    }

    #[test]
    fn ps1_launcher_runs_under_pwsh_seven_not_windows_powershell() {
        let command = ps1_command(
            Path::new(r"C:\npm\codex.ps1"),
            &[OsString::from("--version")],
        );
        assert_eq!(command.get_program(), OsStr::new("pwsh"));
        let args: Vec<&OsStr> = command.get_args().collect();
        assert_eq!(
            args,
            [
                OsStr::new("-NoProfile"),
                OsStr::new("-ExecutionPolicy"),
                OsStr::new("Bypass"),
                OsStr::new("-File"),
                OsStr::new(r"C:\npm\codex.ps1"),
                OsStr::new("--version"),
            ]
        );
    }

    #[test]
    fn returns_none_when_only_the_shim_exists() -> TestResult {
        let root = scratch("none")?;
        let oxide_bin = root.join("bin");
        fs::create_dir_all(&oxide_bin)?;
        fs::write(oxide_bin.join("codex.exe"), b"shim")?;
        let path = env::join_paths([oxide_bin.clone()])?;

        assert!(find_real_codex(&path, &oxide_bin, None).is_none());
        fs::remove_dir_all(&root).ok();
        Ok(())
    }

    #[test]
    fn rejects_release_ids_that_escape_the_releases_directory() {
        let home = Path::new(r"C:\Users\tester\.oxide");
        assert!(active_release_bin(r#"{"active":{"id":"../x"}}"#, home).is_none());
        assert!(active_release_bin(r#"{"active":{"id":"a\\b"}}"#, home).is_none());
        assert!(active_release_bin(r#"{"active":{}}"#, home).is_none());
    }

    #[test]
    fn quote_arg_escapes_quotes_and_trailing_backslashes() {
        assert_eq!(quote_arg("plain"), "\"plain\"");
        assert_eq!(quote_arg("a b"), "\"a b\"");
        assert_eq!(quote_arg(r#"say "hi""#), r#""say \"hi\"""#);
        assert_eq!(quote_arg(r"C:\dir\"), r#""C:\dir\\""#);
        assert_eq!(quote_arg(r#"x\"y"#), r#""x\\\"y""#);
    }

    #[test]
    fn same_dir_matches_canonical_and_textual_forms() -> TestResult {
        let root = scratch("same-dir")?;
        let upper = PathBuf::from(root.to_string_lossy().to_ascii_uppercase());
        assert!(same_dir(&root, &upper));
        assert!(!same_dir(&root, &root.join("other")));
        fs::remove_dir_all(&root).ok();
        Ok(())
    }

    fn write_npm_layout(dir: &Path, with_script: bool) -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        fs::write(dir.join("codex.cmd"), b"cmd")?;
        if with_script {
            let bin = dir
                .join("node_modules")
                .join("@openai")
                .join("codex")
                .join("bin");
            fs::create_dir_all(&bin)?;
            fs::write(bin.join("codex.js"), b"// codex")?;
        }
        Ok(())
    }

    fn script_path(dir: &Path) -> PathBuf {
        dir.join("node_modules")
            .join("@openai")
            .join("codex")
            .join("bin")
            .join("codex.js")
    }

    #[test]
    fn npm_layout_uses_bundled_node_exe_when_present() -> TestResult {
        let root = scratch("npm-bundled")?;
        write_npm_layout(&root, true)?;
        fs::write(root.join("node.exe"), b"node")?;

        let launch = npm_node_launch(&root.join("codex.cmd")).ok_or("npm layout not detected")?;
        assert_eq!(launch.node, root.join("node.exe"));
        assert_eq!(launch.script, script_path(&root));
        fs::remove_dir_all(&root).ok();
        Ok(())
    }

    #[test]
    fn npm_layout_falls_back_to_node_on_path() -> TestResult {
        let root = scratch("npm-path")?;
        write_npm_layout(&root, true)?;

        let launch = npm_node_launch(&root.join("codex.cmd")).ok_or("npm layout not detected")?;
        assert_eq!(launch.node, PathBuf::from("node"));
        assert_eq!(launch.script, script_path(&root));
        fs::remove_dir_all(&root).ok();
        Ok(())
    }

    #[test]
    fn npm_layout_accepts_ps1_and_extensionless_launchers() -> TestResult {
        let root = scratch("npm-names")?;
        write_npm_layout(&root, true)?;

        assert!(npm_node_launch(&root.join("codex.ps1")).is_some());
        assert!(npm_node_launch(&root.join("codex")).is_some());
        fs::remove_dir_all(&root).ok();
        Ok(())
    }

    #[test]
    fn npm_layout_requires_codex_js_beside_the_launcher() -> TestResult {
        let root = scratch("npm-missing")?;
        write_npm_layout(&root, false)?;
        fs::write(root.join("node.exe"), b"node")?;

        assert!(npm_node_launch(&root.join("codex.cmd")).is_none());
        fs::remove_dir_all(&root).ok();
        Ok(())
    }

    #[test]
    fn npm_layout_ignores_native_executables() -> TestResult {
        let root = scratch("npm-exe")?;
        write_npm_layout(&root, true)?;
        fs::write(root.join("codex.exe"), b"exe")?;

        assert!(npm_node_launch(&root.join("codex.exe")).is_none());
        fs::remove_dir_all(&root).ok();
        Ok(())
    }

    #[test]
    fn prepend_moves_release_bin_to_front_without_duplicates() -> TestResult {
        let front = Path::new(r"C:\o\bin");
        let path = env::join_paths([
            Path::new(r"C:\a"),
            Path::new(r"C:\O\BIN\"),
            Path::new(r"C:\b"),
        ])?;
        let joined = prepend_path(front, &path).ok_or("prepend failed")?;
        let entries: Vec<PathBuf> = env::split_paths(&joined).collect();
        assert_eq!(entries[0], front);
        assert_eq!(entries.len(), 3);
        Ok(())
    }
}
