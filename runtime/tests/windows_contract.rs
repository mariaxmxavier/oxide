//! Black-box contracts for the native Windows launchers and upstream Brush.

#![cfg(windows)]

use std::error::Error;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type TestResult = Result<(), Box<dyn Error>>;

const BASH: &str = env!("CARGO_BIN_EXE_bash");
const SH: &str = env!("CARGO_BIN_EXE_sh");

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "oxide contract café {}-{}-{nonce}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }

    fn command(&self, executable: impl AsRef<OsStr>) -> Command {
        let mut command = Command::new(executable);
        command
            .current_dir(&self.0)
            .env("HOME", &self.0)
            .env_remove("BASH_ENV")
            .env_remove("ENV")
            .env_remove("POSIXLY_CORRECT")
            .env_remove("OXIDE_TRACE_PATH")
            .env_remove("OXIDE_RTK_PATH")
            .env_remove("OXIDE_RTK")
            .env_remove("OXIDE_PARENT_SESSION_ID")
            .env_remove("OXIDE_AGENT_PATH")
            .env_remove("OXIDE_CONTRACT_ENV")
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("CODEX_SESSION_ID")
            .env_remove("CODEX_THREAD_ID");
        command
    }

    fn output(&self, executable: &str, args: &[&str]) -> io::Result<Output> {
        self.command(executable).args(args).output()
    }

    fn native_executable(&self) -> TestResult {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/native.rs");
        let compiler = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc.exe".into());
        let output = self
            .command(compiler)
            .arg(source)
            .args(["--edition=2024", "-o", "native café.exe"])
            .output()?;
        assert_status(&output, 0);
        Ok(())
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct RtkHarness {
    fixture: Fixture,
    rtk: PathBuf,
    marker: PathBuf,
    trace: PathBuf,
}

impl RtkHarness {
    fn new() -> Result<Self, Box<dyn Error>> {
        let fixture = Fixture::new()?;
        fixture.native_executable()?;
        let helper = fixture.0.join("native café.exe");
        let rtk = fixture.0.join("rtk.exe");
        fs::copy(&helper, fixture.0.join("git.exe"))?;
        fs::copy(&helper, fixture.0.join("unknown-tool.exe"))?;
        fs::copy(&helper, &rtk)?;
        Ok(Self {
            marker: fixture.0.join("rtk-called.txt"),
            trace: fixture.0.join("logs").join("dispatch.jsonl"),
            fixture,
            rtk,
        })
    }

    fn command(&self, script: &str) -> Command {
        let mut command = self.fixture.command(BASH);
        command
            .env("PATH", &self.fixture.0)
            .env("OXIDE_RTK_PATH", &self.rtk)
            .env("OXIDE_RTK_MARKER", &self.marker)
            .env("OXIDE_TRACE_PATH", &self.trace)
            .args(["-c", script]);
        command
    }

    fn modes(&self) -> Result<Vec<String>, Box<dyn Error>> {
        Ok(trace_records(&self.trace)?
            .into_iter()
            .filter(|record| record["event"] == "external_dispatch")
            .filter_map(|record| record["mode"].as_str().map(str::to_owned))
            .collect())
    }

    fn assert_metrics_are_private(&self) -> TestResult {
        for record in trace_records(&self.trace)?
            .iter()
            .filter(|record| record["event"] == "external_dispatch")
        {
            assert!(record.get("command").is_none());
            assert!(record.get("output").is_none());
            assert!(record["duration_ms"].as_u64().is_some());
        }
        Ok(())
    }
}

/// Owns a shell started by a test. Dropping it terminates the shell and its descendants
/// if the test failed before the shell was stopped, so failed runs leave no helper behind.
struct ProcessTree(Option<Child>);

impl ProcessTree {
    fn spawn(command: &mut Command) -> io::Result<Self> {
        Ok(Self(Some(command.spawn()?)))
    }

    fn child(&mut self) -> io::Result<&mut Child> {
        self.0
            .as_mut()
            .ok_or_else(|| io::Error::other("process tree was already terminated"))
    }

    fn terminate(&mut self) -> TestResult {
        let child = self
            .0
            .as_mut()
            .ok_or_else(|| io::Error::other("process tree was already terminated"))?;
        // taskkill exits non-zero when its target, or a descendant, has already exited. That is
        // a valid end state, so its status is not the verdict. The shell must exit within the
        // deadline; callers verify that the descendants are gone.
        let killed = Command::new("taskkill.exe")
            .args(["/F", "/T", "/PID", &child.id().to_string()])
            .output()?;
        let deadline = Instant::now() + Duration::from_secs(10);
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if Instant::now() >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    format!(
                        "shell did not exit after taskkill (status {:?}): {}",
                        killed.status.code(),
                        String::from_utf8_lossy(&killed.stderr)
                    ),
                )
                .into());
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        self.0 = None;
        assert!(
            !status.success(),
            "terminated shell reported success: {status}"
        );
        Ok(())
    }
}

impl Drop for ProcessTree {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take()
            && matches!(child.try_wait(), Ok(None))
        {
            let _ = Command::new("taskkill.exe")
                .args(["/F", "/T", "/PID", &child.id().to_string()])
                .output();
            let _ = child.wait();
        }
    }
}

fn assert_status(output: &Output, expected: i32) {
    assert_eq!(
        output.status.code(),
        Some(expected),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn nul_fields(bytes: &[u8]) -> Result<Vec<&str>, Box<dyn Error>> {
    Ok(std::str::from_utf8(bytes)?.split('\0').collect())
}

fn trace_records(path: &Path) -> Result<Vec<serde_json::Value>, Box<dyn Error>> {
    Ok(fs::read_to_string(path)?
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()?)
}

#[test]
fn bash_command_forms_load_the_login_path_only_with_login_options() -> TestResult {
    let fixture = Fixture::new()?;
    fs::write(
        fixture.0.join(".bash_profile"),
        "export PATH=\"$OXIDE_CONTRACT_LOGIN_PATH:$PATH\"\n",
    )?;
    let sentinel = fixture.0.join("existing path");
    let login = fixture.0.join("login path");
    // Inside the shell, PATH is colon separated with /c/... entries.
    let posix = |path: &Path| {
        let text = path.to_string_lossy().replace('\\', "/");
        match text.split_once(':') {
            Some((drive, rest)) if drive.len() == 1 => {
                format!("/{}{rest}", drive.to_ascii_lowercase())
            }
            _ => text,
        }
    };
    let sentinel_posix = posix(&sentinel);
    let login_posix = posix(&login);
    let login_path = format!("{login_posix}:{sentinel_posix}");
    let script = r#"printf '%s\n' "$PATH"; exit 23"#;
    for (options, expected) in [
        (&["-c"][..], sentinel_posix.as_str()),
        (&["-lc"][..], login_path.as_str()),
        (&["-c", "-l"][..], login_path.as_str()),
    ] {
        let output = fixture
            .command(BASH)
            .env("PATH", &sentinel)
            .env("OXIDE_CONTRACT_LOGIN_PATH", &login_posix)
            .args(options)
            .arg(script)
            .output()?;
        assert_status(&output, 23);
        assert_eq!(output.stdout, format!("{expected}\n").as_bytes());
        assert_eq!(output.stderr, b"");
    }
    Ok(())
}

#[test]
fn stdin_stdout_stderr_pipelines_and_redirects_preserve_utf8_crlf() -> TestResult {
    let fixture = Fixture::new()?;
    let mut child = fixture
        .command(BASH)
        .args([
            "-c",
            r#"cat | cat >"salída.txt"; cat "salída.txt"; printf 'erro café\n' >&2; printf 'redirected\n' 2>&1"#,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let input = "café 世界\r\nsegunda linha\r\n".as_bytes();
    child
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("missing child stdin"))?
        .write_all(input)?;
    let output = child.wait_with_output()?;
    assert_status(&output, 0);
    assert_eq!(fs::read(fixture.0.join("salída.txt"))?, input);
    assert_eq!(output.stdout, [input, b"redirected\n"].concat());
    assert_eq!(output.stderr, "erro café\n".as_bytes());

    let output = fixture.output(
        BASH,
        &["-c", r#"{ printf 'stdout\n'; printf 'stderr\n' >&2; } >"merged.txt" 2>&1; set -C; printf 'overwrite\n' >"merged.txt""#],
    )?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(fs::read(fixture.0.join("merged.txt"))?, b"stdout\nstderr\n");
    assert_eq!(output.stdout, b"");
    assert_ne!(output.stderr, b"");
    Ok(())
}

#[test]
fn native_program_receives_exact_argv_cwd_and_environment() -> TestResult {
    let fixture = Fixture::new()?;
    fixture.native_executable()?;
    let output = fixture
        .command(BASH)
        .env("OXIDE_CONTRACT_ENV", "valor com espaço")
        .args([
            "-c",
            r#""./native café.exe" record "$@""#,
            "native-fixture",
            "/literal",
            "a b",
            "café 世界",
            "",
            r#"two"quotes\"#,
            "--flag",
        ])
        .output()?;
    assert_status(&output, 0);
    assert_eq!(
        nul_fields(&output.stdout)?,
        [
            fixture.0.to_string_lossy().as_ref(),
            "valor com espaço",
            "/literal",
            "a b",
            "café 世界",
            "",
            r#"two"quotes\"#,
            "--flag",
            ""
        ]
    );
    assert_eq!(output.stderr, b"");
    Ok(())
}

#[test]
fn rtk_wraps_standalone_commands_and_preserves_process_contract() -> TestResult {
    let harness = RtkHarness::new()?;
    let fixture = &harness.fixture;
    let marker = &harness.marker;

    let standalone = harness
        .command("git record standalone")
        .env("OXIDE_CONTRACT_ENV", "kept environment")
        .output()?;
    assert_status(&standalone, 0);
    assert_eq!(
        nul_fields(&standalone.stdout)?,
        [
            fixture.0.to_string_lossy().as_ref(),
            "kept environment",
            "standalone",
            ""
        ]
    );
    assert_eq!(fs::read(marker)?, b"rtk\n");

    fs::remove_file(marker)?;
    let exit_passthrough = harness.command("git exit 23").output()?;
    assert_status(&exit_passthrough, 23);
    assert_eq!(fs::read(marker)?, b"rtk\n");

    let stderr = harness.command("git stderr").output()?;
    assert_status(&stderr, 0);
    assert_eq!(stderr.stderr, b"helper stderr\n");
    assert_eq!(fs::read(marker)?, b"rtk\n");

    fs::remove_file(marker)?;
    let mut stdin_command = harness
        .command("git stdin")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    stdin_command
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("missing shell stdin"))?
        .write_all(b"stdin payload")?;
    let stdin_output = stdin_command.wait_with_output()?;
    assert_status(&stdin_output, 0);
    assert_eq!(stdin_output.stdout, b"stdin payload");
    assert_eq!(fs::read(marker)?, b"rtk\n");

    let modes = harness.modes()?;
    assert_eq!(modes.iter().filter(|mode| **mode == "rtk").count(), 4);
    assert_eq!(modes.iter().filter(|mode| **mode == "raw").count(), 0);
    harness.assert_metrics_are_private()?;
    Ok(())
}

#[test]
fn rtk_keeps_semantic_io_contexts_raw() -> TestResult {
    let harness = RtkHarness::new()?;
    let fixture = &harness.fixture;
    let marker = &harness.marker;

    let pipeline = harness.command("git record pipeline | cat").output()?;
    assert_status(&pipeline, 0);
    assert_eq!(
        nul_fields(&pipeline.stdout)?,
        [fixture.0.to_string_lossy().as_ref(), "", "pipeline", ""]
    );
    assert!(!marker.exists(), "pipeline stage was sent through RTK");

    let redirected = harness
        .command("git record redirected > output.txt")
        .output()?;
    assert_status(&redirected, 0);
    assert_eq!(redirected.stdout, b"");
    assert_eq!(
        nul_fields(&fs::read(fixture.0.join("output.txt"))?)?,
        [fixture.0.to_string_lossy().as_ref(), "", "redirected", ""]
    );
    assert!(!marker.exists(), "redirected command was sent through RTK");

    fs::write(fixture.0.join("input.txt"), b"explicit stdin payload")?;
    let redirected_stdin = harness.command("git stdin < input.txt").output()?;
    assert_status(&redirected_stdin, 0);
    assert_eq!(redirected_stdin.stdout, b"explicit stdin payload");
    assert!(
        !marker.exists(),
        "stdin-redirection command was sent through RTK"
    );

    let redirected_stderr = harness.command("git stderr 2> stderr.txt").output()?;
    assert_status(&redirected_stderr, 0);
    assert_eq!(redirected_stderr.stderr, b"");
    assert_eq!(fs::read(fixture.0.join("stderr.txt"))?, b"helper stderr\n");
    assert!(
        !marker.exists(),
        "stderr-redirection command was sent through RTK"
    );

    let here_document = harness
        .command("git stdin <<'EOF'\nhere document\nEOF")
        .output()?;
    assert_status(&here_document, 0);
    assert_eq!(here_document.stdout, b"here document\n");
    assert!(
        !marker.exists(),
        "here-document command was sent through RTK"
    );

    let substitution = harness
        .command("value=$(git plain substituted); printf '%s' \"$value\"")
        .output()?;
    assert_status(&substitution, 0);
    assert_eq!(substitution.stdout, b"substituted");
    assert!(
        !marker.exists(),
        "command substitution was sent through RTK"
    );

    let process_substitution = harness
        .command("read value < <(git plain process-substituted); printf '%s' \"$value\"")
        .output()?;
    assert_status(&process_substitution, 0);
    assert_eq!(process_substitution.stdout, b"process-substituted");
    assert!(
        !marker.exists(),
        "process substitution command was sent through RTK"
    );
    Ok(())
}

#[test]
fn rtk_falls_back_raw_for_opt_out_missing_path_and_unknown_commands() -> TestResult {
    let harness = RtkHarness::new()?;
    let fixture = &harness.fixture;
    let marker = &harness.marker;

    let raw_opt_out = harness
        .command("git record raw")
        .env("OXIDE_RTK", "0")
        .output()?;
    assert_status(&raw_opt_out, 0);
    assert!(!marker.exists(), "OXIDE_RTK=0 did not bypass RTK");

    let missing_path = fixture.0.join("missing-rtk.exe");
    let missing_rtk = harness
        .command("git record missing")
        .env("OXIDE_RTK_PATH", &missing_path)
        .output()?;
    assert_status(&missing_rtk, 0);
    assert_eq!(
        nul_fields(&missing_rtk.stdout)?,
        [fixture.0.to_string_lossy().as_ref(), "", "missing", ""]
    );
    assert!(
        !marker.exists(),
        "missing RTK path did not fall back to raw"
    );

    let unstartable_path = fixture.0.join("unstartable-rtk.exe");
    fs::write(&unstartable_path, b"not a Windows executable")?;
    let unstartable_rtk = harness
        .command("git record unstartable")
        .env("OXIDE_RTK_PATH", &unstartable_path)
        .output()?;
    assert_status(&unstartable_rtk, 0);
    assert_eq!(
        nul_fields(&unstartable_rtk.stdout)?,
        [fixture.0.to_string_lossy().as_ref(), "", "unstartable", ""]
    );
    assert!(
        !marker.exists(),
        "an unstartable RTK executable did not fall back to raw"
    );

    let unsupported = harness
        .command("unknown-tool.exe record unsupported")
        .output()?;
    assert_status(&unsupported, 0);
    assert_eq!(
        nul_fields(&unsupported.stdout)?,
        [fixture.0.to_string_lossy().as_ref(), "", "unsupported", ""]
    );
    assert!(!marker.exists(), "unsupported command was sent through RTK");

    let explicit_path = format!(
        "\"{}\" record explicit-path",
        fixture.0.join("git.exe").display()
    );
    let path_qualified = harness.command(&explicit_path).output()?;
    assert_status(&path_qualified, 0);
    assert_eq!(
        nul_fields(&path_qualified.stdout)?,
        [
            fixture.0.to_string_lossy().as_ref(),
            "",
            "explicit-path",
            ""
        ]
    );
    assert!(
        !marker.exists(),
        "path-qualified command was sent through RTK"
    );
    Ok(())
}

#[test]
fn shell_quoting_reaches_native_argv_without_glob_or_parameter_expansion() -> TestResult {
    let fixture = Fixture::new()?;
    fixture.native_executable()?;
    // `*.none` has no matches in the working directory, so both the quoted and the
    // unquoted form must stay literal. `$HOME` is expanded once by the shell.
    let output = fixture.output(
        BASH,
        &[
            "-c",
            r#""./native café.exe" record '*.none' *.none "$HOME" 'a  b' "" x\ y"#,
        ],
    )?;
    assert_status(&output, 0);
    let home = fixture.0.to_string_lossy();
    assert_eq!(
        nul_fields(&output.stdout)?,
        [
            home.as_ref(),
            "",
            "*.none",
            "*.none",
            home.as_ref(),
            "a  b",
            "",
            "x y",
            ""
        ]
    );
    Ok(())
}

#[test]
fn native_program_output_survives_a_pipeline() -> TestResult {
    let fixture = Fixture::new()?;
    fixture.native_executable()?;
    let output = fixture.output(BASH, &["-c", r#""./native café.exe" record one two | cat"#])?;
    assert_status(&output, 0);
    let home = fixture.0.to_string_lossy();
    assert_eq!(
        nul_fields(&output.stdout)?,
        [home.as_ref(), "", "one", "two", ""]
    );
    Ok(())
}

#[test]
fn bat_file_launch_preserves_arguments_and_exit_code() -> TestResult {
    let fixture = Fixture::new()?;
    fs::write(
        fixture.0.join("batch file.bat"),
        b"@echo off\r\necho %~1\r\necho %~2\r\nexit /b 17\r\n",
    )?;
    let output = fixture.output(BASH, &["-c", r#""./batch file.bat" /literal "two words""#])?;
    assert_status(&output, 17);
    assert_eq!(output.stdout, b"/literal\r\ntwo words\r\n");
    assert_eq!(output.stderr, b"");
    Ok(())
}

#[test]
fn missing_command_exits_127_and_reports_on_stderr() -> TestResult {
    let fixture = Fixture::new()?;
    let output = fixture.output(BASH, &["-c", "oxide-contract-missing-command"])?;
    assert_status(&output, 127);
    assert_eq!(output.stdout, b"");
    assert_ne!(output.stderr, b"");
    Ok(())
}

#[test]
fn sh_entry_point_runs_lf_posix_scripts_with_spaced_unicode_paths() -> TestResult {
    let fixture = Fixture::new()?;
    fs::write(
        fixture.0.join("recipe café.sh"),
        "test \"${SHELLOPTS#*:posix}\" != \"$SHELLOPTS\" || exit 25\nprintf 'receita %s\\n' \"$1\"\n",
    )?;
    let result = fixture.output(SH, &["./recipe café.sh", "café"])?;
    assert_status(&result, 0);
    assert_eq!(result.stdout, "receita café\n".as_bytes());
    // The Bash entry point is not in POSIX mode, so the same script must fail its check.
    let result = fixture.output(BASH, &["./recipe café.sh", "café"])?;
    assert_status(&result, 25);
    Ok(())
}

#[test]
fn crlf_script_file_keeps_a_trailing_cr_in_its_final_word() -> TestResult {
    // Documented in README.md (Script line endings): as with GNU bash on Linux, a CR before
    // LF is not stripped. It stays part of the last word of each line, so the value printed
    // between brackets ends with a CR.
    let fixture = Fixture::new()?;
    fs::write(
        fixture.0.join("recipe café.sh"),
        "printf '[%s]\\n' \"$1\"\r\n",
    )?;
    for entry in [SH, BASH] {
        let result = fixture.output(entry, &["./recipe café.sh", "café"])?;
        assert_status(&result, 0);
        assert_eq!(result.stdout, "[café\r]\n".as_bytes());
        assert_eq!(result.stderr, b"");
    }
    Ok(())
}

#[test]
#[ignore = "requires native GNU Make in PATH or OXIDE_CONTRACT_MAKE"]
fn native_make_runs_a_posix_recipe_through_sh() -> TestResult {
    let fixture = Fixture::new()?;
    fs::write(
        fixture.0.join("Makefile"),
        "all:\n\t@test \"$${SHELLOPTS#*:posix}\" != \"$$SHELLOPTS\" && . './recipe café.sh'\n",
    )?;
    fs::write(
        fixture.0.join("recipe café.sh"),
        "printf 'receita café\\n'\n",
    )?;
    let make = std::env::var_os("OXIDE_CONTRACT_MAKE").unwrap_or_else(|| "make.exe".into());
    let sh = SH.replace('\\', "/");
    let output = fixture
        .command(make)
        .arg(format!("SHELL={sh}"))
        .args(["--no-print-directory", "all"])
        .output()?;
    assert_status(&output, 0);
    assert_eq!(output.stdout, "receita café\n".as_bytes());
    assert_eq!(output.stderr, b"");
    Ok(())
}

#[test]
fn trace_is_opt_in() -> TestResult {
    let fixture = Fixture::new()?;
    assert_status(&fixture.output(BASH, &["-c", "true"])?, 0);
    assert_status(
        &fixture
            .command(BASH)
            .args(["-c", "true"])
            .env("OXIDE_TRACE_PATH", "")
            .output()?,
        0,
    );
    assert_eq!(fs::read_dir(&fixture.0)?.count(), 0);
    Ok(())
}

#[test]
fn trace_write_failure_does_not_change_the_shell_exit_status() -> TestResult {
    let fixture = Fixture::new()?;
    // The trace parent is a regular file, so the trace cannot be written.
    fs::write(fixture.0.join("blocker.txt"), b"file")?;
    let output = fixture
        .command(BASH)
        .env("OXIDE_TRACE_PATH", "blocker.txt/trace.jsonl")
        .args(["-c", "exit 5"])
        .output()?;
    assert_status(&output, 5);
    assert_eq!(output.stdout, b"");
    assert_eq!(output.stderr, b"");
    assert_eq!(fs::read(fixture.0.join("blocker.txt"))?, b"file");
    Ok(())
}

#[test]
fn trace_appends_after_existing_records_and_keeps_them() -> TestResult {
    let fixture = Fixture::new()?;
    fs::create_dir(fixture.0.join("logs"))?;
    let historical = "{\"schema_version\":1,\"event\":\"legacy\"}\n";
    fs::write(fixture.0.join("logs/trace.jsonl"), historical)?;
    let output = fixture
        .command(BASH)
        .env("OXIDE_TRACE_PATH", "logs/trace.jsonl")
        .args(["-c", "exit 3"])
        .output()?;
    assert_status(&output, 3);

    let contents = fs::read_to_string(fixture.0.join("logs/trace.jsonl"))?;
    assert!(contents.starts_with(historical));
    let records = trace_records(&fixture.0.join("logs/trace.jsonl"))?;
    assert_eq!(records.len(), 3);
    assert_eq!(records[0]["event"], "legacy");
    assert_eq!(records[1]["event"], "start");
    assert_eq!(records[2]["event"], "exit");
    assert_eq!(records[2]["exit_code"], 3);
    Ok(())
}

#[test]
fn concurrent_trace_has_complete_versioned_records_without_argument_or_env_values() -> TestResult {
    let fixture = Fixture::new()?;
    let run = |code: u8| {
        fixture
            .command(BASH)
            .env("OXIDE_TRACE_PATH", "logs/trace.jsonl")
            .env("OXIDE_TRACE_PRIVATE", "unsaved environment value")
            .arg("-c")
            .arg(format!(
                ": 'unsaved argument value'; sleep 0.3; exit {code}"
            ))
            .spawn()
    };
    let mut first = run(13)?;
    let mut second = run(29)?;
    assert_eq!(first.wait()?.code(), Some(13));
    assert_eq!(second.wait()?.code(), Some(29));

    let trace = fixture.0.join("logs/trace.jsonl");
    let contents = fs::read_to_string(&trace)?;
    assert!(contents.ends_with('\n'));
    let records = trace_records(&trace)?;
    assert_eq!(records.len(), 6);
    assert_eq!(
        records
            .iter()
            .filter(|record| record["event"] == "start")
            .count(),
        2
    );
    for (process, code) in [(first, 13), (second, 29)] {
        let invocation: Vec<_> = records
            .iter()
            .filter(|record| record["pid"] == process.id())
            .collect();
        assert_eq!(invocation.len(), 2);
        assert_eq!(invocation[0]["event"], "start");
        assert_eq!(invocation[1]["event"], "exit");
        assert_eq!(invocation[1]["exit_code"], code);
        for (record, fields) in [(invocation[0], 5), (invocation[1], 6)] {
            assert_eq!(record["schema_version"], 1);
            assert_eq!(record["component"], "oxide-runtime");
            assert!(record["ts"].is_string());
            assert_eq!(record.as_object().map(serde_json::Map::len), Some(fields));
        }
    }
    let dispatches: Vec<_> = records
        .iter()
        .filter(|record| record["event"] == "external_dispatch")
        .collect();
    assert_eq!(dispatches.len(), 2);
    for record in dispatches {
        assert_eq!(record["mode"], "raw");
        assert_eq!(record.as_object().map(serde_json::Map::len), Some(8));
        assert!(record["duration_ms"].as_u64().is_some());
    }
    assert!(!contents.contains("unsaved argument value"));
    assert!(!contents.contains("unsaved environment value"));
    Ok(())
}

fn wait_for_native_pid(fixture: &Fixture, shell: &mut Child) -> io::Result<u32> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(text) = fs::read_to_string(fixture.0.join("native.pid"))
            && let Ok(pid) = text.parse()
        {
            return Ok(pid);
        }
        if shell.try_wait()?.is_some() {
            return Err(io::Error::other("shell exited before helper wrote its PID"));
        }
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "native helper did not start",
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn native_pid_is_running(fixture: &Fixture, pid: u32) -> io::Result<bool> {
    let output = fixture
        .command("tasklist.exe")
        .args(["/NH", "/FO", "CSV", "/FI", &format!("PID eq {pid}")])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(String::from_utf8_lossy(&output.stderr)));
    }
    Ok(String::from_utf8_lossy(&output.stdout).contains(&format!(",\"{pid}\",")))
}

#[test]
fn timed_out_shell_process_tree_exits() -> TestResult {
    let fixture = Fixture::new()?;
    fixture.native_executable()?;
    let mut shell = ProcessTree::spawn(
        fixture
            .command(BASH)
            .args(["-c", r#""./native café.exe" wait & wait"#]),
    )?;
    let pid = wait_for_native_pid(&fixture, shell.child()?)?;
    assert!(
        native_pid_is_running(&fixture, pid)?,
        "native PID {pid} must exist before termination"
    );

    shell.terminate()?;

    let deadline = Instant::now() + Duration::from_secs(5);
    while native_pid_is_running(&fixture, pid)? {
        assert!(
            Instant::now() < deadline,
            "timed-out native PID {pid} is still running"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}
