//! Command-line interface of `oxide-rtk`.
//!
//! Each step is printed on stdout as `[n/N] <name> ... <result>`. Usage errors
//! go to stderr with exit code 2. The argument parser is hand-written.

use std::path::PathBuf;

use crate::application::services::install::{InstallOptions, StepReport, StepResult};

/// Exit code for success.
pub const EXIT_OK: u8 = 0;
/// Exit code for a failed step.
pub const EXIT_FAILURE: u8 = 1;
/// Exit code for invalid command-line usage.
pub const EXIT_USAGE: u8 = 2;

/// Help text printed for `--help` and after usage errors.
pub const USAGE: &str = "usage:
  oxide-rtk install [--dry-run] [--home <dir>] [--local-app-data <dir>]
  oxide-rtk status [--home <dir>] [--local-app-data <dir>]
  oxide-rtk --help

Installs rtk (Rust Token Killer) to <home>\\.oxide\\bin\\rtk.exe and, unless --home
or --local-app-data is given, wires its hooks into Claude Code and Codex.
Defaults come from USERPROFILE and LOCALAPPDATA.";

/// Directories the install works in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    /// User home directory (`USERPROFILE`), holding `.oxide\bin`.
    pub home: PathBuf,
    /// Local application data (`LOCALAPPDATA`), holding the Oxide cache.
    pub local_app_data: PathBuf,
}

/// Environment defaults for paths that are not given on the command line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Defaults {
    /// Value of `USERPROFILE`, if set.
    pub home: Option<PathBuf>,
    /// Value of `LOCALAPPDATA`, if set.
    pub local_app_data: Option<PathBuf>,
}

/// A parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// `--help` or `-h` anywhere on the command line.
    Help,
    /// `install`.
    Install {
        /// Directories to install into.
        paths: Paths,
        /// Install options.
        options: InstallOptions,
    },
    /// `status`.
    Status {
        /// Directories to check.
        paths: Paths,
    },
}

/// Invalid command line; the message names the offending argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageError(pub String);

/// Parsed flags shared by `install` and `status`.
struct Flags {
    paths: Paths,
    dry_run: bool,
    explicit_paths: bool,
}

/// Parses the arguments after the program name.
///
/// # Errors
/// Returns [`UsageError`] for a missing or unknown command, an unknown or
/// duplicate flag, a flag without its value, or a missing home or local app data.
pub fn parse(args: &[String], defaults: &Defaults) -> Result<Command, UsageError> {
    if args
        .iter()
        .any(|argument| argument == "--help" || argument == "-h")
    {
        return Ok(Command::Help);
    }
    match args.split_first() {
        None => Err(usage("missing command: install or status")),
        Some((command, rest)) if command == "install" => {
            let flags = parse_flags(rest, true, defaults)?;
            Ok(Command::Install {
                paths: flags.paths,
                options: InstallOptions {
                    dry_run: flags.dry_run,
                    // Explicit paths mean a test or sandbox install: leave ~/.claude and ~/.codex alone.
                    configure_agents: !flags.explicit_paths,
                },
            })
        }
        Some((command, rest)) if command == "status" => {
            let flags = parse_flags(rest, false, defaults)?;
            Ok(Command::Status { paths: flags.paths })
        }
        Some((command, _)) => Err(usage(&format!("unknown command '{command}'"))),
    }
}

/// Prints one line per step and returns the process exit code.
#[must_use]
pub fn report(reports: &[StepReport]) -> u8 {
    let mut code = EXIT_OK;
    for step in reports {
        println!(
            "[{}/{}] {} ... {}",
            step.number,
            step.total,
            step.name,
            label(&step.result)
        );
        if matches!(step.result, StepResult::Failed(_)) {
            code = EXIT_FAILURE;
        }
    }
    code
}

/// Text shown after a step's name.
fn label(result: &StepResult) -> String {
    match result {
        StepResult::Ok => "ok".to_owned(),
        StepResult::AlreadyDone => "skipped (already done)".to_owned(),
        StepResult::Planned => "planned".to_owned(),
        StepResult::Failed(reason) => format!("FAILED: {reason}"),
    }
}

/// Parses the flags after a command name.
fn parse_flags(
    args: &[String],
    allow_dry_run: bool,
    defaults: &Defaults,
) -> Result<Flags, UsageError> {
    let mut dry_run = false;
    let mut home = None;
    let mut local_app_data = None;
    let mut rest = args.iter();
    while let Some(argument) = rest.next() {
        match argument.as_str() {
            "--dry-run" if allow_dry_run => dry_run = true,
            "--home" => set_once(&mut home, "--home", rest.next())?,
            "--local-app-data" => set_once(&mut local_app_data, "--local-app-data", rest.next())?,
            other => return Err(usage(&format!("unknown argument '{other}'"))),
        }
    }
    let explicit_paths = home.is_some() || local_app_data.is_some();
    let home = home
        .or_else(|| defaults.home.clone())
        .ok_or_else(|| usage("USERPROFILE is not set; pass --home <dir>"))?;
    let local_app_data = local_app_data
        .or_else(|| defaults.local_app_data.clone())
        .ok_or_else(|| usage("LOCALAPPDATA is not set; pass --local-app-data <dir>"))?;
    Ok(Flags {
        paths: Paths {
            home,
            local_app_data,
        },
        dry_run,
        explicit_paths,
    })
}

/// Stores a directory flag's value, rejecting a repeated flag or a missing value.
fn set_once(
    slot: &mut Option<PathBuf>,
    flag: &str,
    value: Option<&String>,
) -> Result<(), UsageError> {
    if slot.is_some() {
        return Err(usage(&format!("{flag} given twice")));
    }
    let value = value.ok_or_else(|| usage(&format!("{flag} requires a directory")))?;
    *slot = Some(PathBuf::from(value));
    Ok(())
}

/// Builds a usage error with the given message.
fn usage(message: &str) -> UsageError {
    UsageError(message.to_owned())
}
