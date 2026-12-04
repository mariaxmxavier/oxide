//! Command-line interface of `oxide-shell` (spec section 3.3).
//!
//! Every command prints exactly one JSON object on stdout and diagnostics on
//! stderr, appends one record to `<log-dir>/oxide/<stream>.jsonl`, and returns
//! exit code 0 (ok), 1 (check or validation failure) or 2 (usage error).
//! The argument parser is hand-written; it accepts `--flag value` and
//! `--flag=value` and rejects unknown, duplicate, or misplaced flags.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::application::ports::configuration::{
    AgentConfigurator, Clock, ConfigurationError, EnvironmentReader, FileStore, LogRecord, LogSink,
    LogStream,
};
use crate::application::ports::discovery::{AgentLocator, DiscoveryError, ShellLocator};
use crate::application::services::configuration::ConfigurationService;
use crate::application::services::installation::InstallationService;
use crate::application::services::verification::{CheckStatus, VerificationService};
use crate::domain::agents::codex_review_warnings;
use crate::domain::commands::{Agent, CommandKind, DryRun};
use crate::domain::environment::{EnvironmentVariable, ShellPath};
use crate::infrastructure::agents::codex::configuration::CONFIG_FILE;

/// Exit code for success.
pub const EXIT_OK: i32 = 0;
/// Exit code for a failed check, validation, or operation.
pub const EXIT_FAILURE: i32 = 1;
/// Exit code for invalid command-line usage.
pub const EXIT_USAGE: i32 = 2;

/// Help text printed for `--help` and after usage errors.
pub const USAGE: &str = "usage:
  oxide-shell discover [--log-dir <dir>]
  oxide-shell configure codex --shell <bash.exe> [--codex-home <dir>] [--dry-run] [--log-dir <dir>]
  oxide-shell configure claude --shell <bash.exe> [--dry-run] [--log-dir <dir>]
  oxide-shell verify --shell <bash.exe> [--log-dir <dir>]
  oxide-shell --help

Each command prints one JSON object on stdout. Exit codes: 0 ok, 1 failure, 2 usage.
Logs are appended to <log-dir>/oxide/{installation,configuration,runtime}.jsonl
(default <log-dir>: ~/.oxide/logs).";

/// Ports and services the CLI dispatches to; wired by `main`.
pub struct Context<'a> {
    /// Process environment (home directory, `CODEX_HOME`).
    pub env: &'a dyn EnvironmentReader,
    /// File access used to read the configuration before a change (for the diff).
    pub files: &'a dyn FileStore,
    /// JSONL log writer.
    pub log: &'a dyn LogSink,
    /// Timestamp source for log records.
    pub clock: &'a dyn Clock,
    /// Locates the pinned Sill install for `discover`.
    pub locator: &'a dyn ShellLocator,
    /// Reports installed agent versions for `discover`.
    pub agents: &'a dyn AgentLocator,
    /// Configurator for `configure codex`.
    pub codex: &'a dyn AgentConfigurator,
    /// Configurator for `configure claude`.
    pub claude: &'a dyn AgentConfigurator,
    /// Contract verification for `verify`.
    pub verification: &'a VerificationService<'a>,
}

/// Options shared by the commands; which ones are accepted depends on the command.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Options {
    /// `--shell <path>`.
    pub shell: Option<PathBuf>,
    /// `--codex-home <dir>`.
    pub codex_home: Option<PathBuf>,
    /// `--log-dir <dir>`.
    pub log_dir: Option<PathBuf>,
    /// `--dry-run`.
    pub dry_run: bool,
}

/// A parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invocation {
    /// `--help` anywhere on the command line.
    Help,
    /// A command with its options.
    Command(CommandKind, Options),
}

/// Invalid command line; the message names the offending argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageError(pub String);

/// Parses the arguments after the program name.
///
/// # Errors
/// Returns [`UsageError`] for a missing or unknown command or agent, an
/// unknown or duplicate flag, a flag without its value, or a missing `--shell`.
pub fn parse(args: &[String]) -> Result<Invocation, UsageError> {
    if args
        .iter()
        .any(|argument| argument == "--help" || argument == "-h")
    {
        return Ok(Invocation::Help);
    }
    let (kind, rest) = match args {
        [] => return Err(usage("missing command")),
        [command, rest @ ..] if command == "discover" => (CommandKind::Discover, rest),
        [command, rest @ ..] if command == "verify" => (CommandKind::Verify, rest),
        [command, agent, rest @ ..] if command == "configure" && agent == "codex" => {
            (CommandKind::ConfigureCodex, rest)
        }
        [command, agent, rest @ ..] if command == "configure" && agent == "claude" => {
            (CommandKind::ConfigureClaude, rest)
        }
        [command, agent, ..] if command == "configure" => {
            return Err(usage(&format!(
                "unknown agent '{agent}': expected codex or claude"
            )));
        }
        [command] if command == "configure" => {
            return Err(usage("configure requires an agent: codex or claude"));
        }
        [command, ..] => return Err(usage(&format!("unknown command '{command}'"))),
    };
    let options = parse_options(kind, rest)?;
    if kind != CommandKind::Discover && options.shell.is_none() {
        return Err(usage(&format!(
            "--shell <path> is required for {}",
            kind.name()
        )));
    }
    Ok(Invocation::Command(kind, options))
}

fn usage(message: &str) -> UsageError {
    UsageError(message.to_owned())
}

/// Flags each command accepts.
const fn allowed_flags(kind: CommandKind) -> &'static [&'static str] {
    match kind {
        CommandKind::Discover => &["--log-dir"],
        CommandKind::ConfigureCodex => &["--shell", "--codex-home", "--dry-run", "--log-dir"],
        CommandKind::ConfigureClaude => &["--shell", "--dry-run", "--log-dir"],
        CommandKind::Verify => &["--shell", "--log-dir"],
    }
}

fn parse_options(kind: CommandKind, rest: &[String]) -> Result<Options, UsageError> {
    let mut options = Options::default();
    let mut arguments = rest.iter();
    while let Some(argument) = arguments.next() {
        let (flag, inline) = match argument.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => (flag, Some(value.to_owned())),
            _ => (argument.as_str(), None),
        };
        if !allowed_flags(kind).contains(&flag) {
            return Err(usage(&format!(
                "unexpected argument '{argument}' for {}",
                kind.name()
            )));
        }
        if flag == "--dry-run" {
            if inline.is_some() {
                return Err(usage("--dry-run takes no value"));
            }
            if options.dry_run {
                return Err(usage("--dry-run given more than once"));
            }
            options.dry_run = true;
            continue;
        }
        let value = match inline {
            Some(value) => value,
            None => arguments
                .next()
                .filter(|value| !value.starts_with("--"))
                .cloned()
                .ok_or_else(|| usage(&format!("{flag} requires a value")))?,
        };
        if value.is_empty() {
            return Err(usage(&format!("{flag} requires a non-empty value")));
        }
        let slot = match flag {
            "--shell" => &mut options.shell,
            "--codex-home" => &mut options.codex_home,
            _ => &mut options.log_dir,
        };
        if slot.is_some() {
            return Err(usage(&format!("{flag} given more than once")));
        }
        *slot = Some(PathBuf::from(value));
    }
    Ok(options)
}

/// Runs the command line and returns the process exit code.
#[must_use]
pub fn run(args: &[String], context: &Context<'_>) -> i32 {
    match parse(args) {
        Ok(Invocation::Help) => {
            println!("{USAGE}");
            EXIT_OK
        }
        Err(UsageError(message)) => {
            eprintln!("oxide-shell: {message}\n\n{USAGE}");
            print_json(&json!({ "ok": false, "error": "usage", "detail": message }));
            EXIT_USAGE
        }
        Ok(Invocation::Command(kind, options)) => execute(kind, &options, context),
    }
}

/// Log outcome of a command (ADR 0003): `ok`, `failed` (a check or validation
/// did not hold) or `error` (an operation could not be performed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Ok,
    Failed,
    Error,
}

impl Outcome {
    const fn label(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Failed => "failed",
            Self::Error => "error",
        }
    }
}

/// What a command produced: the stdout object and the log detail.
struct Report {
    outcome: Outcome,
    output: Map<String, Value>,
    detail: String,
    warnings: Vec<String>,
}

impl Report {
    fn ok(output: Map<String, Value>, detail: String) -> Self {
        Self {
            outcome: Outcome::Ok,
            output,
            detail,
            warnings: Vec::new(),
        }
    }

    fn problem(outcome: Outcome, detail: String) -> Self {
        let mut output = Map::new();
        output.insert("error".to_owned(), Value::String(detail.clone()));
        Self {
            outcome,
            output,
            detail,
            warnings: Vec::new(),
        }
    }

    fn with_warnings(mut self, warnings: Vec<String>) -> Self {
        self.warnings = warnings;
        self
    }
}

fn execute(kind: CommandKind, options: &Options, context: &Context<'_>) -> i32 {
    let report = match kind {
        CommandKind::Discover => discover(context),
        CommandKind::ConfigureCodex | CommandKind::ConfigureClaude => {
            configure(kind, options, context)
        }
        CommandKind::Verify => verify(options, context),
    };
    let ok = report.outcome == Outcome::Ok;
    let mut output = Map::new();
    output.insert("command".to_owned(), Value::String(kind.name().to_owned()));
    output.insert("ok".to_owned(), Value::Bool(ok));
    if let Some(agent) = kind.agent() {
        output.insert("agent".to_owned(), Value::String(agent.name().to_owned()));
    }
    output.extend(report.output);
    let warnings = report.warnings;
    output.insert(
        "warnings".to_owned(),
        Value::Array(warnings.iter().cloned().map(Value::String).collect()),
    );
    print_json(&Value::Object(output));
    for warning in &warnings {
        eprintln!("{warning}");
    }
    if !ok {
        eprintln!("oxide-shell: {}: {}", kind.name(), report.detail);
    }
    write_log(kind, options, context, report.outcome, &report.detail);
    if ok { EXIT_OK } else { EXIT_FAILURE }
}

fn discover(context: &Context<'_>) -> Report {
    match InstallationService::new(context.locator, context.agents).discover() {
        Ok(report) => {
            let path = report.shell.path.display();
            let detail = format!("{} at {path}", report.shell.version);
            let warnings = codex_review_warnings(report.codex_version.as_deref());
            let mut output = Map::new();
            output.insert("shell".to_owned(), Value::String(path));
            output.insert("version".to_owned(), Value::String(report.shell.version));
            output.insert("source".to_owned(), Value::String(report.shell.source));
            output.insert(
                "codex_version".to_owned(),
                report
                    .codex_version
                    .clone()
                    .map_or(Value::Null, Value::String),
            );
            Report::ok(output, detail).with_warnings(warnings)
        }
        Err(error) => Report::problem(discovery_outcome(&error), error.to_string()),
    }
}

const fn discovery_outcome(error: &DiscoveryError) -> Outcome {
    match error {
        DiscoveryError::NotInstalled { .. } | DiscoveryError::VersionMismatch { .. } => {
            Outcome::Failed
        }
        DiscoveryError::Probe(_) => Outcome::Error,
    }
}

fn configure(kind: CommandKind, options: &Options, context: &Context<'_>) -> Report {
    let shell = match shell_path(options) {
        Ok(shell) => shell,
        Err(report) => return report,
    };
    let dry_run = DryRun::new(options.dry_run);
    if !kind.writes_configuration() {
        return configure_claude(&shell, dry_run, context);
    }
    let Some(home) = codex_home(options, context.env) else {
        return Report::problem(
            Outcome::Failed,
            "cannot resolve the Codex home: pass --codex-home or set USERPROFILE".to_owned(),
        );
    };
    let warnings = codex_review_warnings(context.agents.installed_version(Agent::Codex).as_deref());
    if !warnings.is_empty() {
        let detail = format!("skipped configure codex: {}", warnings.join("; "));
        let mut output = Map::new();
        output.insert("dry_run".to_owned(), Value::Bool(dry_run.is_enabled()));
        output.insert("changed".to_owned(), Value::Bool(false));
        output.insert("applied".to_owned(), Value::Bool(false));
        output.insert("backup".to_owned(), Value::Null);
        output.insert(
            "summary".to_owned(),
            Value::String("skipped: Codex version needs patch review".to_owned()),
        );
        return Report::ok(output, detail).with_warnings(warnings);
    }
    let previous = context
        .files
        .read(&home.join(CONFIG_FILE))
        .ok()
        .flatten()
        .unwrap_or_default();
    let outcome = match ConfigurationService::new(context.codex).run(&shell, &home, dry_run) {
        Ok(outcome) => outcome,
        Err(error) => return Report::problem(configuration_outcome(&error), error.to_string()),
    };
    let plan = &outcome.plan;
    let target = plan
        .target
        .as_ref()
        .map(|target| target.display().to_string())
        .unwrap_or_default();
    let applied = plan.changed && !dry_run.is_enabled();
    let diff = plan
        .content
        .as_deref()
        .map(|content| line_diff(&previous, content))
        .unwrap_or_default();
    let backup = outcome
        .backup
        .as_ref()
        .map(|backup| backup.display().to_string());
    let detail = match (&backup, applied, plan.changed) {
        (Some(backup), true, _) => format!("wrote {target}; backup {backup}"),
        (None, true, _) => format!("wrote {target} (no previous file)"),
        (_, false, true) => format!("dry run: would change {target}"),
        (_, false, false) => format!("unchanged {target}"),
    };
    let mut output = Map::new();
    output.insert("dry_run".to_owned(), Value::Bool(dry_run.is_enabled()));
    output.insert("target".to_owned(), Value::String(target));
    output.insert("changed".to_owned(), Value::Bool(plan.changed));
    output.insert("applied".to_owned(), Value::Bool(applied));
    output.insert(
        "backup".to_owned(),
        backup.map_or(Value::Null, Value::String),
    );
    output.insert("summary".to_owned(), Value::String(plan.summary.clone()));
    output.insert(
        "diff".to_owned(),
        Value::Array(diff.into_iter().map(Value::String).collect()),
    );
    Report::ok(output, detail)
}

fn configure_claude(shell: &ShellPath, dry_run: DryRun, context: &Context<'_>) -> Report {
    // Claude Code reads its shell from the environment, which only the
    // PowerShell installer sets; this command validates and reports the value.
    let outcome = match ConfigurationService::new(context.claude).run(shell, Path::new(""), dry_run)
    {
        Ok(outcome) => outcome,
        Err(error) => {
            return Report::problem(configuration_outcome(&error), error.to_string());
        }
    };
    let env: Map<String, Value> = outcome
        .plan
        .env
        .iter()
        .map(|variable| {
            (
                variable.name().to_owned(),
                Value::String(variable.value().to_owned()),
            )
        })
        .collect();
    let names: Vec<&str> = outcome
        .plan
        .env
        .iter()
        .map(EnvironmentVariable::name)
        .collect();
    let detail = format!("validated {} for {}", shell.display(), names.join(", "));
    let mut output = Map::new();
    output.insert("dry_run".to_owned(), Value::Bool(dry_run.is_enabled()));
    output.insert("env".to_owned(), Value::Object(env));
    output.insert("applied".to_owned(), Value::Bool(false));
    output.insert(
        "summary".to_owned(),
        Value::String(outcome.plan.summary.clone()),
    );
    Report::ok(output, detail)
}

const fn configuration_outcome(error: &ConfigurationError) -> Outcome {
    match error {
        ConfigurationError::InvalidShell(_) | ConfigurationError::Toml(_) => Outcome::Failed,
        ConfigurationError::Discovery(error) => discovery_outcome(error),
        ConfigurationError::Io { .. } => Outcome::Error,
    }
}

fn verify(options: &Options, context: &Context<'_>) -> Report {
    let shell = match shell_path(options) {
        Ok(shell) => shell,
        Err(report) => return report,
    };
    if !context.files.is_file(shell.as_path()) {
        return Report::problem(
            Outcome::Failed,
            format!("shell does not exist: {}", shell.display()),
        );
    }
    let report = context.verification.verify(&shell);
    let count = |status: CheckStatus| {
        report
            .results
            .iter()
            .filter(|result| result.status == status)
            .count()
    };
    let (passed, failed, skipped) = (
        count(CheckStatus::Passed),
        count(CheckStatus::Failed),
        count(CheckStatus::Skipped),
    );
    let failed_names: Vec<&str> = report
        .results
        .iter()
        .filter(|result| result.status == CheckStatus::Failed)
        .map(|result| result.name.as_str())
        .collect();
    let mut detail = format!(
        "{} {passed} passed, {failed} failed, {skipped} skipped",
        shell.display()
    );
    if !failed_names.is_empty() {
        detail = format!("{detail}: {}", failed_names.join(", "));
    }
    let checks: Vec<Value> = report
        .results
        .iter()
        .map(|result| {
            json!({
                "name": result.name,
                "status": result.status.label(),
                "detail": result.detail,
            })
        })
        .collect();
    let mut output = Map::new();
    output.insert("shell".to_owned(), Value::String(shell.display()));
    output.insert(
        "summary".to_owned(),
        json!({ "passed": passed, "failed": failed, "skipped": skipped }),
    );
    output.insert("checks".to_owned(), Value::Array(checks));
    let outcome = if report.passed() {
        Outcome::Ok
    } else {
        Outcome::Failed
    };
    Report {
        outcome,
        output,
        detail,
        warnings: Vec::new(),
    }
}

fn shell_path(options: &Options) -> Result<ShellPath, Report> {
    let path = options.shell.clone().unwrap_or_default();
    ShellPath::new(path).map_err(|error| Report::problem(Outcome::Failed, error.to_string()))
}

/// The user's home directory from `USERPROFILE`, falling back to `HOME`.
fn home_directory(env: &dyn EnvironmentReader) -> Option<PathBuf> {
    ["USERPROFILE", "HOME"]
        .into_iter()
        .filter_map(|name| env.get(name))
        .find(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// `--codex-home`, else `CODEX_HOME` (as Codex itself resolves it), else `~/.codex`.
fn codex_home(options: &Options, env: &dyn EnvironmentReader) -> Option<PathBuf> {
    options
        .codex_home
        .clone()
        .or_else(|| {
            env.get("CODEX_HOME")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        })
        .or_else(|| home_directory(env).map(|home| home.join(".codex")))
}

/// `--log-dir`, else `~/.oxide/logs`.
fn log_directory(options: &Options, env: &dyn EnvironmentReader) -> Option<PathBuf> {
    options
        .log_dir
        .clone()
        .or_else(|| home_directory(env).map(|home| home.join(".oxide").join("logs")))
}

const fn log_stream(kind: CommandKind) -> LogStream {
    match kind {
        CommandKind::Discover => LogStream::Installation,
        CommandKind::ConfigureCodex | CommandKind::ConfigureClaude => LogStream::Configuration,
        CommandKind::Verify => LogStream::Runtime,
    }
}

/// Appends the command record; a write failure is reported on stderr and
/// never changes the command's result (ADR 0003).
fn write_log(
    kind: CommandKind,
    options: &Options,
    context: &Context<'_>,
    outcome: Outcome,
    detail: &str,
) {
    let Some(log_dir) = log_directory(options, context.env) else {
        eprintln!("oxide-shell: warning: no log directory (pass --log-dir or set USERPROFILE)");
        return;
    };
    let record = LogRecord::new(
        context.clock.timestamp(),
        kind.name(),
        outcome.label(),
        detail,
    );
    if let Err(error) = context.log.append(&log_dir, log_stream(kind), &record) {
        eprintln!(
            "oxide-shell: warning: cannot write log in {}: {error}",
            log_dir.display()
        );
    }
}

fn print_json(value: &Value) {
    println!("{value}");
}

/// Changed lines between two texts, `-` for removed and `+` for added, in order.
///
/// Uses a longest-common-subsequence table over lines; configuration files
/// are small, so the quadratic table is acceptable.
fn line_diff(before: &str, after: &str) -> Vec<String> {
    let old: Vec<&str> = before.lines().collect();
    let new: Vec<&str> = after.lines().collect();
    let mut common = vec![vec![0_usize; new.len() + 1]; old.len() + 1];
    for (i, old_line) in old.iter().enumerate().rev() {
        for (j, new_line) in new.iter().enumerate().rev() {
            common[i][j] = if old_line == new_line {
                common[i + 1][j + 1] + 1
            } else {
                common[i + 1][j].max(common[i][j + 1])
            };
        }
    }
    let mut diff = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < old.len() && j < new.len() {
        if old[i] == new[j] {
            i += 1;
            j += 1;
        } else if common[i + 1][j] >= common[i][j + 1] {
            diff.push(format!("-{}", old[i]));
            i += 1;
        } else {
            diff.push(format!("+{}", new[j]));
            j += 1;
        }
    }
    diff.extend(old[i..].iter().map(|line| format!("-{line}")));
    diff.extend(new[j..].iter().map(|line| format!("+{line}")));
    diff
}

#[cfg(test)]
#[path = "../../tests/entrypoints/cli/mod.rs"]
mod tests;
