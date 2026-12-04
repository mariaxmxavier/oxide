//! Composition root for `oxide`.
//!
//! Constructs the infrastructure adapters, builds [`application::ports::Ports`], wraps them
//! in an [`application::services::install::InstallService`] and hands the arguments to
//! `entrypoints::cli::run`. Nothing else wires adapters.

mod application;
mod domain;
mod entrypoints;
mod infrastructure;

use std::process::ExitCode;

use application::ports::Ports;
use application::services::install::InstallService;
use infrastructure::log::{JsonlInstallLog, SystemClock};
use infrastructure::manifest::FileManifestSource;
use infrastructure::platform::windows::environment::PowerShellEnvironment;
use infrastructure::platform::windows::filesystem::StdFileSystem;
use infrastructure::platform::windows::process::ProcessRunner;
use infrastructure::reporter::TerminalReporter;
use infrastructure::state::JsonStateStore;
use infrastructure::tools::archive::TarArchive;
use infrastructure::tools::download::CurlDownloader;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    let runner = ProcessRunner;
    let fs = StdFileSystem;
    let env = PowerShellEnvironment::new();
    let downloader = CurlDownloader::new(&runner);
    let archive = TarArchive::new(&runner);
    let reporter = TerminalReporter::for_stdout();
    let clock = SystemClock;
    // The installation log path depends on `--home`, so each record carries its own path
    // (`LogRecord::path`); the adapter's constructor path is not used for install records.
    let log = JsonlInstallLog::new(&clock);
    let manifests = FileManifestSource;
    let state = JsonStateStore;

    let service = InstallService::new(Ports {
        runner: &runner,
        fs: &fs,
        env: &env,
        downloader: &downloader,
        archive: &archive,
        reporter: &reporter,
        log: &log,
        clock: &clock,
        manifests: &manifests,
        state: &state,
        running_exe: std::env::current_exe().ok(),
    });
    let code = entrypoints::cli::run(&args, &service);
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
