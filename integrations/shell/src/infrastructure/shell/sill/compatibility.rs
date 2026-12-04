//! Contract checks that a Sill build must pass before Oxide accepts it (spec 3.3).
//!
//! Each check is one small, independent script run through the `ShellRunner`.
//! The trace check is added by the verification service itself because it
//! needs the trace file.

use crate::application::ports::execution::ContractCheck;
use crate::domain::checks::{Check, Expectation, StdoutMatch};
use crate::domain::environment::EnvironmentVariable;

/// Variable used to prove that the caller's environment reaches the script.
const ENV_PROBE: &str = "OXIDE_VERIFY_PROBE";

/// Prefix of the working directory created by `main` for `verify`.
pub const WORKDIR_PREFIX: &str = "oxide-verify-";

/// Claude Code's snapshot contract for `bash -c -l <script>` (Claude research):
/// `PATH` contains `/usr/bin` or `/bin`, every entry before it is POSIX-style
/// (`/c/`, `/mingw64/`, `/ucrt64/`, `/clangarm64/`, `/usr/`, `/opt/`), and no
/// login function or alias carries the `# Shadow find/grep` marker.
const SNAPSHOT_SCRIPT: &str = r##"shadow=$({ declare -f; alias; } 2>/dev/null)
case $shadow in *"# Shadow find/grep"*) echo "login shell defines # Shadow find/grep"; exit 1;; esac
case ":$PATH:" in *:/usr/bin:*|*:/bin:*) ;; *) echo "PATH lacks /usr/bin and /bin: $PATH"; exit 1;; esac
IFS=:
for entry in $PATH; do
  case $entry in
    /usr/bin|/bin) echo snapshot-path-ok; exit 0;;
    /[a-z]/*|/mingw64/*|/ucrt64/*|/clangarm64/*|/usr/*|/opt/*) ;;
    *) echo "PATH entry before /usr/bin is not POSIX-style: $entry"; exit 1;;
  esac
done
echo "PATH lacks /usr/bin and /bin"
exit 1"##;

/// Sill contract: argv shapes, snapshot shape, exit status, encoding, pipes,
/// redirection, cwd, environment, and stdin bytes.
pub struct SillContract;

impl ContractCheck for SillContract {
    fn checks(&self) -> Vec<Check> {
        vec![
            equals("argv-c", &["-c", "echo oxide-probe"], "oxide-probe\n"),
            equals("argv-lc", &["-lc", "echo oxide-probe"], "oxide-probe\n"),
            equals(
                "argv-c-l-snapshot-shape",
                &["-c", "-l", SNAPSHOT_SCRIPT],
                "snapshot-path-ok\n",
            ),
            Check {
                name: "exit-status",
                argv: args(&["-c", "exit 7"]),
                env: Vec::new(),
                stdin: Vec::new(),
                expectation: Expectation {
                    exit_code: 7,
                    stdout: StdoutMatch::Any,
                },
            },
            equals("utf8", &["-c", "echo h\u{e9}llo"], "h\u{e9}llo\n"),
            equals("pipes", &["-c", "echo abc | cat"], "abc\n"),
            equals(
                "redirect-append",
                &[
                    "-c",
                    "echo a > oxide-r.txt && echo b >> oxide-r.txt && cat oxide-r.txt",
                ],
                "a\nb\n",
            ),
            equals(
                "redirect-clobber",
                &["-c", "set -C; echo c >| oxide-r.txt && cat oxide-r.txt"],
                "c\n",
            ),
            equals("redirect-stderr", &["-c", "{ echo e 1>&2; } 2>&1"], "e\n"),
            Check {
                name: "cwd-inheritance",
                argv: args(&["-c", "pwd"]),
                env: Vec::new(),
                stdin: Vec::new(),
                expectation: Expectation {
                    exit_code: 0,
                    stdout: StdoutMatch::Contains(WORKDIR_PREFIX.to_owned()),
                },
            },
            env_check("env-passthrough", Vec::new()),
            env_check(
                "env-passthrough-no-defaults",
                vec![EnvironmentVariable::new("SILL_NO_ENV_DEFAULTS", "1")],
            ),
            Check {
                name: "crlf-stdin-passthrough",
                argv: args(&["-c", "cat"]),
                env: Vec::new(),
                stdin: b"a\r\nb\r\n".to_vec(),
                expectation: Expectation {
                    exit_code: 0,
                    stdout: StdoutMatch::Equals(b"a\r\nb\r\n".to_vec()),
                },
            },
        ]
    }
}

fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn equals(name: &'static str, argv: &[&str], stdout: &str) -> Check {
    Check {
        name,
        argv: args(argv),
        env: Vec::new(),
        stdin: Vec::new(),
        expectation: Expectation {
            exit_code: 0,
            stdout: StdoutMatch::Equals(stdout.as_bytes().to_vec()),
        },
    }
}

/// A value set by the caller must reach the script unchanged, with or without
/// Sill's environment defaults.
fn env_check(name: &'static str, mut env: Vec<EnvironmentVariable>) -> Check {
    env.push(EnvironmentVariable::new(ENV_PROBE, "present ok"));
    Check {
        name,
        argv: args(&["-c", &format!("printf '%s\n' \"${ENV_PROBE}\"")]),
        env,
        stdin: Vec::new(),
        expectation: Expectation {
            exit_code: 0,
            stdout: StdoutMatch::Equals(b"present ok\n".to_vec()),
        },
    }
}

#[cfg(test)]
#[path = "../../../../tests/infrastructure/shell/sill/compatibility/mod.rs"]
mod tests;
