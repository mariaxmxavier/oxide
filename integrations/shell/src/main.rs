//! Composition root for `oxide-shell`.
//!
//! Wires the Windows adapters into the application services and hands the
//! resulting context to the command-line entrypoint. Business rules live in
//! `domain` and `application`; this file contains no decisions of its own.

mod application;
mod domain;
mod entrypoints;
mod infrastructure;

use std::path::PathBuf;

use application::services::verification::VerificationService;
use entrypoints::cli::{self, Context};
use infrastructure::agents::claude::configuration::ClaudeConfigurator;
use infrastructure::agents::codex::compatibility::CodexArgvContract;
use infrastructure::agents::codex::configuration::CodexConfigurator;
use infrastructure::agents::codex::discovery::CodexCli;
use infrastructure::platform::windows::clock::SystemClock;
use infrastructure::platform::windows::environment::ProcessEnvironment;
use infrastructure::platform::windows::filesystem::{JsonlLogSink, StdFileStore};
use infrastructure::shell::sill::compatibility::{SillContract, WORKDIR_PREFIX};
use infrastructure::shell::sill::discovery::SillInstall;
use infrastructure::shell::sill::execution::SillRunner;
use infrastructure::terminal::{Style, Terminal};

/// Sill release that this build of `oxide-shell` accepts (pinned in `dependencies/sill`).
const PINNED_SILL_VERSION: &str = "0.6.4";
/// `[release] shell_dir` in `dependencies/sill/dependency.toml`: where the installer puts `bash.exe`.
const PINNED_SILL_SHELL_DIR: &str = "sill";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = ProcessEnvironment;
    let files = StdFileStore;
    let clock = SystemClock;
    let log = JsonlLogSink;
    let runner = SillRunner;
    let sill = SillInstall::new(
        &runner,
        sill_install_root(&env),
        PINNED_SILL_VERSION,
        PINNED_SILL_SHELL_DIR,
    );
    let codex_cli = CodexCli;
    let codex = CodexConfigurator::new(&files, &clock);
    let claude = ClaudeConfigurator::new(&sill, &files, &clock);
    let workdir = std::env::temp_dir().join(format!("{WORKDIR_PREFIX}{}", std::process::id()));
    if let Err(error) = std::fs::create_dir_all(&workdir) {
        eprintln!(
            "{}",
            Terminal::stderr().paint(
                Style::Warn,
                &format!(
                    "oxide-shell: cannot create verify workdir {}: {error}",
                    workdir.display()
                )
            )
        );
    }
    let verification = VerificationService::new(
        &runner,
        vec![Box::new(SillContract), Box::new(CodexArgvContract)],
        &files,
        &env,
        workdir.clone(),
    );
    let context = Context {
        env: &env,
        files: &files,
        log: &log,
        clock: &clock,
        locator: &sill,
        agents: &codex_cli,
        codex: &codex,
        claude: &claude,
        verification: &verification,
    };
    let code = cli::run(&args, &context);
    // Best effort: the verify workdir is a temporary directory owned by this process.
    let _ = std::fs::remove_dir_all(&workdir);
    std::process::exit(code);
}

/// Returns `%LOCALAPPDATA%\Oxide\sill`, the root that holds versioned Sill installs.
fn sill_install_root(env: &ProcessEnvironment) -> PathBuf {
    use application::ports::configuration::EnvironmentReader;
    env.get("LOCALAPPDATA")
        .map(|base| PathBuf::from(base).join("Oxide").join("sill"))
        .unwrap_or_default()
}
