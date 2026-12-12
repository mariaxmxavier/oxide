//! Hand-written argument parser and command dispatch for `oxide`.
//!
//! `oxide install`, `oxide uninstall` and `oxide status` are parsed into a [`Command`]
//! with its [`Options`]. [`run`] executes the command through the install service and
//! maps the returned [`RunSummary`] to an exit code: `0` when every step is ok, skipped
//! or warned, `1` when a step failed (or `status` found a missing step), `2` for a usage
//! error. The parser accepts `--flag value` and `--flag=value`, and rejects unknown,
//! duplicate or misplaced flags. Nothing here touches the OS directly.

use std::io::Write;
use std::path::PathBuf;

use thiserror::Error;

use crate::application::services::install::InstallService;
use crate::domain::options::Options;
use crate::domain::outcome::RunSummary;

/// Exit code: every step ok, skipped or warned (and `status` found nothing missing).
pub const EXIT_OK: i32 = 0;
/// Exit code: a step failed, or `status` found a missing step.
pub const EXIT_FAILURE: i32 = 1;
/// Exit code: the command line is invalid.
pub const EXIT_USAGE: i32 = 2;

/// Help text printed for `--help` and after usage errors.
pub const USAGE: &str = concat!(
    "oxide ",
    env!("CARGO_PKG_VERSION"),
    ": installs the Brush-based Bash runtime and agent configuration.

usage:
  oxide install [--verbose] [--force] [--dry-run] [--home <dir>]
                [--local-app-data <dir>]
  oxide uninstall [--dry-run] [--home <dir>] [--local-app-data <dir>]
  oxide status [--home <dir>] [--local-app-data <dir>]
  oxide rtk install|update [--verbose] [--dry-run] [--home <dir>] [--local-app-data <dir>]
  oxide rtk status|uninstall [--dry-run] [--home <dir>] [--local-app-data <dir>]
  oxide --help

options:
  --verbose                print each child command line under its step
  --force                  run every step, even when its check is satisfied
  --dry-run                check only: print what would change, write nothing
  --home <dir>             base for ~/.oxide (default: %USERPROFILE%)
  --local-app-data <dir>   base for Oxide\\ (default: %LOCALAPPDATA%); the user
                           environment is not changed when either override is given
exit codes: 0 ok, 1 a step failed (or status found a missing step), 2 usage error"
);

/// A subcommand of `oxide`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// `oxide install`: runs install steps 1-16.
    Install,
    /// `oxide uninstall`: runs uninstall steps U1-U4.
    Uninstall,
    /// `oxide status`: runs `check()` only.
    Status,
    /// `oxide rtk install`: installs the release pinned in the repository.
    RtkInstall,
    /// `oxide rtk update`: updates to the release pinned in the repository.
    RtkUpdate,
    /// `oxide rtk status`: checks the pinned release.
    RtkStatus,
    /// `oxide rtk uninstall`: removes Oxide's pinned RTK release.
    RtkUninstall,
}

impl Command {
    /// Name as typed on the command line.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Command::Install => "install",
            Command::Uninstall => "uninstall",
            Command::Status => "status",
            Command::RtkInstall => "rtk install",
            Command::RtkUpdate => "rtk update",
            Command::RtkStatus => "rtk status",
            Command::RtkUninstall => "rtk uninstall",
        }
    }

    /// Whether this command accepts `flag`.
    const fn accepts(self, flag: Flag) -> bool {
        match self {
            Command::Install => true,
            Command::Uninstall => matches!(flag, Flag::DryRun | Flag::Home | Flag::LocalAppData),
            Command::Status => matches!(flag, Flag::Home | Flag::LocalAppData),
            Command::RtkInstall | Command::RtkUpdate => matches!(
                flag,
                Flag::Verbose | Flag::DryRun | Flag::Home | Flag::LocalAppData
            ),
            Command::RtkStatus => matches!(flag, Flag::Home | Flag::LocalAppData),
            Command::RtkUninstall => {
                matches!(flag, Flag::DryRun | Flag::Home | Flag::LocalAppData)
            }
        }
    }
}

/// A parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invocation {
    /// `--help` or `-h` anywhere on the command line.
    Help,
    /// A command with its options.
    Run(Command, Options),
}

/// Invalid command line; the message names the offending argument.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{0}")]
pub struct UsageError(pub String);

/// Options that appear on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flag {
    Verbose,
    Force,
    DryRun,
    Home,
    LocalAppData,
}

impl Flag {
    /// Maps a literal flag name to its variant.
    fn parse(name: &str) -> Option<Self> {
        match name {
            "--verbose" => Some(Flag::Verbose),
            "--force" => Some(Flag::Force),
            "--dry-run" => Some(Flag::DryRun),
            "--home" => Some(Flag::Home),
            "--local-app-data" => Some(Flag::LocalAppData),
            _ => None,
        }
    }

    /// True for flags that take a `<dir>` value.
    const fn takes_value(self) -> bool {
        matches!(self, Flag::Home | Flag::LocalAppData)
    }

    /// Name as typed on the command line.
    const fn name(self) -> &'static str {
        match self {
            Flag::Verbose => "--verbose",
            Flag::Force => "--force",
            Flag::DryRun => "--dry-run",
            Flag::Home => "--home",
            Flag::LocalAppData => "--local-app-data",
        }
    }
}

/// Parses the arguments after the program name.
///
/// `--help` or `-h` anywhere on the line yields [`Invocation::Help`], even when other
/// arguments are wrong.
///
/// # Errors
/// Returns [`UsageError`] for a missing or unknown command, a flag the command does not
/// accept (for example `--force` on `uninstall`), a duplicate flag, a value flag without
/// its value, a boolean flag with a value, or an empty value.
pub fn parse(args: &[String]) -> Result<Invocation, UsageError> {
    if args
        .iter()
        .any(|argument| argument == "--help" || argument == "-h")
    {
        return Ok(Invocation::Help);
    }
    let Some((name, rest)) = args.split_first() else {
        return Err(UsageError(
            "missing command: expected install, uninstall, status or rtk".to_owned(),
        ));
    };
    let (command, rest) = if name == "rtk" {
        let Some((subcommand, tail)) = rest.split_first() else {
            return Err(UsageError(
                "missing RTK command: expected install, update, status or uninstall".to_owned(),
            ));
        };
        (parse_rtk_command(subcommand)?, tail)
    } else {
        (parse_command(name)?, rest)
    };
    let options = parse_options(command, rest)?;
    Ok(Invocation::Run(command, options))
}

fn parse_rtk_command(name: &str) -> Result<Command, UsageError> {
    match name {
        "install" => Ok(Command::RtkInstall),
        "update" => Ok(Command::RtkUpdate),
        "status" => Ok(Command::RtkStatus),
        "uninstall" => Ok(Command::RtkUninstall),
        other => Err(UsageError(format!(
            "unknown RTK command '{other}': expected install, update, status or uninstall"
        ))),
    }
}

fn parse_command(name: &str) -> Result<Command, UsageError> {
    match name {
        "install" => Ok(Command::Install),
        "uninstall" => Ok(Command::Uninstall),
        "status" => Ok(Command::Status),
        other => Err(UsageError(format!(
            "unknown command '{other}': expected install, uninstall or status"
        ))),
    }
}

fn parse_options(command: Command, rest: &[String]) -> Result<Options, UsageError> {
    let mut options = Options::default();
    let mut seen: Vec<Flag> = Vec::new();
    let mut arguments = rest.iter();
    while let Some(argument) = arguments.next() {
        let (name, inline) = match argument.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value)),
            _ => (argument.as_str(), None),
        };
        let flag = Flag::parse(name)
            .filter(|flag| command.accepts(*flag))
            .ok_or_else(|| {
                UsageError(format!(
                    "unexpected argument '{argument}' for {}",
                    command.name()
                ))
            })?;
        if seen.contains(&flag) {
            return Err(UsageError(format!("{} given more than once", flag.name())));
        }
        seen.push(flag);
        if flag.takes_value() {
            let value = match inline {
                Some(value) => value.to_owned(),
                None => arguments
                    .next()
                    .filter(|value| !value.starts_with("--"))
                    .cloned()
                    .ok_or_else(|| UsageError(format!("{} requires a value", flag.name())))?,
            };
            if value.is_empty() {
                return Err(UsageError(format!(
                    "{} requires a non-empty value",
                    flag.name()
                )));
            }
            let path = PathBuf::from(value);
            match flag {
                Flag::Home => options.home = Some(path),
                Flag::LocalAppData => options.local_app_data = Some(path),
                Flag::Verbose | Flag::Force | Flag::DryRun => {}
            }
        } else {
            if inline.is_some() {
                return Err(UsageError(format!("{} takes no value", flag.name())));
            }
            match flag {
                Flag::Verbose => options.verbose = true,
                Flag::Force => options.force = true,
                Flag::DryRun => options.dry_run = true,
                Flag::Home | Flag::LocalAppData => {}
            }
        }
    }
    Ok(options)
}

/// Maps a run summary to the process exit code.
///
/// A failed step always yields [`EXIT_FAILURE`]. For `status`, a step that is missing is
/// counted in `planned` and also yields [`EXIT_FAILURE`].
#[must_use]
pub const fn exit_code(command: Command, summary: &RunSummary) -> i32 {
    if summary.failed > 0 {
        return EXIT_FAILURE;
    }
    match command {
        Command::Status | Command::RtkStatus if summary.planned > 0 => EXIT_FAILURE,
        Command::Install
        | Command::Uninstall
        | Command::Status
        | Command::RtkInstall
        | Command::RtkUpdate
        | Command::RtkStatus
        | Command::RtkUninstall => EXIT_OK,
    }
}

/// Parses and runs the command line and returns the process exit code.
///
/// `args` excludes the program name. Help goes to stdout; a usage error goes to stderr
/// followed by the usage text. All other output comes from the install service through
/// its reporter port.
#[must_use]
pub fn run(args: &[String], service: &InstallService<'_>) -> i32 {
    match parse(args) {
        Ok(Invocation::Help) => {
            let _ = writeln!(std::io::stdout(), "{USAGE}");
            EXIT_OK
        }
        Ok(Invocation::Run(command, options)) => {
            let summary = match command {
                Command::Install => service.install(&options),
                Command::Uninstall => service.uninstall(&options),
                Command::Status => service.status(&options),
                Command::RtkInstall => service.rtk_install(&options),
                Command::RtkUpdate => service.rtk_update(&options),
                Command::RtkStatus => service.rtk_status(&options),
                Command::RtkUninstall => service.rtk_uninstall(&options),
            };
            exit_code(command, &summary)
        }
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "oxide: {error}\n\n{USAGE}");
            EXIT_USAGE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Command, Invocation, USAGE, parse};

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn parses_rtk_install_and_update_with_dry_run_and_path_overrides()
    -> Result<(), super::UsageError> {
        let install = parse(&args(&["rtk", "install", "--dry-run", "--home", "C:/home"]))?;
        let update = parse(&args(&["rtk", "update", "--local-app-data=C:/local"]))?;
        assert!(
            matches!(install, Invocation::Run(Command::RtkInstall, options) if options.dry_run && options.home.is_some())
        );
        assert!(
            matches!(update, Invocation::Run(Command::RtkUpdate, options) if options.local_app_data.is_some())
        );
        Ok(())
    }

    #[test]
    fn parses_rtk_status_and_uninstall_and_advertises_them_in_help() -> Result<(), super::UsageError>
    {
        let status = parse(&args(&["rtk", "status"]))?;
        let uninstall = parse(&args(&["rtk", "uninstall", "--dry-run"]))?;
        assert!(matches!(status, Invocation::Run(Command::RtkStatus, _)));
        assert!(
            matches!(uninstall, Invocation::Run(Command::RtkUninstall, options) if options.dry_run)
        );
        assert!(USAGE.contains("oxide rtk install|update"));
        assert!(USAGE.contains("oxide rtk status|uninstall"));
        Ok(())
    }

    #[test]
    fn rejects_unknown_rtk_subcommands() {
        assert!(parse(&args(&["rtk", "hook"])).is_err());
    }
}
