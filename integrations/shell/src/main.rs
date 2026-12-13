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

use application::ports::configuration::EnvironmentReader;
use application::services::verification::VerificationService;
use entrypoints::cli::{self, Context};
use infrastructure::agents::claude::configuration::ClaudeConfigurator;
use infrastructure::agents::codex::compatibility::CodexArgvContract;
use infrastructure::agents::codex::configuration::CodexConfigurator;
use infrastructure::agents::codex::discovery::CodexCli;
use infrastructure::platform::windows::clock::SystemClock;
use infrastructure::platform::windows::environment::ProcessEnvironment;
use infrastructure::platform::windows::filesystem::{JsonlLogSink, StdFileStore};
use infrastructure::shell::brush::compatibility::{BrushContract, WORKDIR_PREFIX};
use infrastructure::shell::brush::discovery::BrushInstall;
use infrastructure::shell::brush::execution::BrushRunner;
use infrastructure::terminal::{Style, Terminal};

/// Brush version used by the bundled Oxide runtime.
const PINNED_BRUSH_VERSION: &str = "0.5.0";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Long-running and Codex-only commands bypass the agent-configuration context below.
    match args.first().map(String::as_str) {
        Some("mcp") => std::process::exit(entrypoints::mcp_server::run()),
        Some("doctor") if args.get(1).map(String::as_str) == Some("claude") => {
            std::process::exit(entrypoints::claude_doctor::run(&args[2..]))
        }
        Some("doctor") => std::process::exit(entrypoints::codex_doctor::run(&args[1..])),
        _ => {}
    }
    let env = ProcessEnvironment;
    let files = StdFileStore;
    let clock = SystemClock;
    let log = JsonlLogSink;
    let runner = BrushRunner;
    let brush = BrushInstall::new(
        &runner,
        env.get("USERPROFILE")
            .map_or_default(|base| PathBuf::from(base).join(".oxide").join("bin")),
        PINNED_BRUSH_VERSION,
    );
    let codex_cli = CodexCli;
    let codex = CodexConfigurator::new(&files, &clock);
    let claude = ClaudeConfigurator::new(&brush, &files, &clock);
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
        vec![Box::new(BrushContract), Box::new(CodexArgvContract)],
        &files,
        &env,
        workdir.clone(),
    );
    let context = Context {
        env: &env,
        files: &files,
        log: &log,
        clock: &clock,
        locator: &brush,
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
