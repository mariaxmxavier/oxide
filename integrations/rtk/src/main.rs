//! Composition root for `oxide-rtk`.
//!
//! Wires the Windows adapters into the rtk install service and hands the
//! result to the command-line entrypoint. Business rules live in `domain` and
//! `application`; this file contains no decisions of its own.

mod application;
mod domain;
mod entrypoints;
mod infrastructure;

use std::path::PathBuf;
use std::process::ExitCode;

use application::ports::Ports;
use application::services::install::RtkService;
use domain::layout::RtkLayout;
use entrypoints::cli::{self, Command, Defaults};
use infrastructure::filesystem::StdFileSystem;
use infrastructure::manifest;
use infrastructure::process::StdRunner;
use infrastructure::tools::{CurlDownloader, TarArchive};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let defaults = Defaults {
        home: std::env::var_os("USERPROFILE").map(PathBuf::from),
        local_app_data: std::env::var_os("LOCALAPPDATA").map(PathBuf::from),
    };
    let command = match cli::parse(&args, &defaults) {
        Ok(command) => command,
        Err(cli::UsageError(message)) => {
            eprintln!("oxide-rtk: {message}\n{}", cli::USAGE);
            return ExitCode::from(cli::EXIT_USAGE);
        }
    };
    let (paths, install) = match command {
        Command::Help => {
            println!("{}", cli::USAGE);
            return ExitCode::from(cli::EXIT_OK);
        }
        Command::Install { paths, options } => (paths, Some(options)),
        Command::Status { paths } => (paths, None),
    };
    let pin = match manifest::load_pin() {
        Ok(pin) => pin,
        Err(error) => {
            eprintln!("oxide-rtk: invalid dependencies/rtk/dependency.toml: {error}");
            return ExitCode::from(cli::EXIT_FAILURE);
        }
    };
    let layout = RtkLayout::new(&paths.home, &paths.local_app_data, &pin.version, &pin.asset);
    let runner = StdRunner;
    let downloader = CurlDownloader::new(&runner);
    let archive = TarArchive::new(&runner);
    let files = StdFileSystem;
    let ports = Ports {
        runner: &runner,
        downloader: &downloader,
        archive: &archive,
        fs: &files,
    };
    let service = RtkService::new(pin, layout, ports);
    let reports = match install {
        Some(options) => service.install(options),
        None => service.status(),
    };
    ExitCode::from(cli::report(&reports))
}
