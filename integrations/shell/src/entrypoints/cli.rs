//! Command-line interface of `oxide-shell` (spec section 3.3).
//!
//! Every command prints exactly one JSON object on stdout and diagnostics on
//! stderr, appends one record to `<log-dir>/oxide/<stream>.jsonl`, and returns
//! exit code 0 (ok), 1 (check or validation failure) or 2 (usage error).
//! The argument parser is hand-written; it accepts `--flag value` and
//! `--flag=value` and rejects unknown, duplicate, or misplaced flags.

use std::io::Write;
use std::path::PathBuf;

use serde_json::{Map, Value, json};

use crate::application::ports::configuration::{
    AgentConfigurator, Clock, ConfigurationError, ConfigurationStatus, EnvironmentReader,
    FileStore, LogRecord, LogSink, LogStream,
};
use crate::application::ports::discovery::{AgentLocator, DiscoveryError, ShellLocator};
use crate::application::services::configuration::ConfigurationService;
use crate::application::services::installation::InstallationService;
use crate::application::services::verification::{CheckStatus, VerificationService};
use crate::domain::agent_path::AGENT_PATH_VARIABLE;
use crate::domain::agents::codex_review_warnings;
use crate::domain::commands::{CommandKind, DryRun};
use crate::domain::environment::ShellPath;
use crate::infrastructure::agents::claude::hook as claude_hook;
use crate::infrastructure::rtk::RtkRewriter;
use crate::infrastructure::terminal::{Style, Terminal};

/// Exit code for success.
pub const EXIT_OK: i32 = 0;
/// Exit code for a failed check, validation, or operation.
pub const EXIT_FAILURE: i32 = 1;
/// Exit code for invalid command-line usage.
pub const EXIT_USAGE: i32 = 2;

/// Help text printed for `--help` and after usage errors.
pub const USAGE: &str = "usage:
  oxide-shell discover [--log-dir <dir>] [--no-log]
  oxide-shell configure codex --shell <bash.exe> [--codex-home <dir>] [--dry-run] [--log-dir <dir>] [--no-log]
  oxide-shell configure claude --shell <bash.exe> [--dry-run] [--log-dir <dir>] [--no-log]
  oxide-shell verify --shell <bash.exe> [--log-dir <dir>] [--no-log]
  oxide-shell hook claude-pre-tool-use              (Claude Code PreToolUse hook; stdin JSON)
  oxide-shell mcp                                   (oxide-bash MCP server; JSON-RPC on stdin)
  oxide-shell doctor codex [--fix] [--codex-home <dir>] [--no-log]
  oxide-shell doctor claude [--fix] [--no-log]
  oxide-shell --help

Each command prints one JSON object on stdout. Exit codes: 0 ok, 1 failure, 2 usage.
Configuration reports configured, unchanged, agent-absent, or unsupported.
In a dry run, configured describes a planned change and applied is false.
Logs are appended to <log-dir>/oxide/{installation,configuration,runtime}.jsonl
(default <log-dir>: ~/.oxide/logs).";

/// Ports and services the CLI dispatches to; wired by `main`.
pub struct Context<'a> {
    /// Process environment (home directory, `CODEX_HOME`).
    pub env: &'a dyn EnvironmentReader,
    /// File access used to check the verification shell path.
    pub files: &'a dyn FileStore,
    /// JSONL log writer.
    pub log: &'a dyn LogSink,
    /// Timestamp source for log records.
    pub clock: &'a dyn Clock,
    /// Locates the pinned Brush install for `discover`.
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
    /// `--no-log`.
    pub no_log: bool,
}

/// A parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invocation {
    /// `--help` anywhere on the command line.
    Help,
    /// `hook <name>`: a Claude Code hook. Reads its payload from stdin, always exits 0,
    /// and prints only a hook response or nothing.
    Hook(String),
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
    // Hooks run inside the agent's tool loop: a usage error (exit 2) would block the tool call.
    // A bare `hook` with no name is routed here too, so it exits 0 instead of a usage error.
    if let [command, rest @ ..] = args
        && command == "hook"
    {
        return Ok(Invocation::Hook(rest.first().cloned().unwrap_or_default()));
    }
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
        CommandKind::Discover => &["--log-dir", "--no-log"],
        CommandKind::ConfigureCodex => &[
            "--shell",
            "--codex-home",
            "--dry-run",
            "--log-dir",
            "--no-log",
        ],
        CommandKind::ConfigureClaude => &["--shell", "--dry-run", "--log-dir", "--no-log"],
        CommandKind::Verify => &["--shell", "--log-dir", "--no-log"],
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
        if flag == "--no-log" {
            if inline.is_some() {
                return Err(usage("--no-log takes no value"));
            }
            if options.no_log {
                return Err(usage("--no-log given more than once"));
            }
            options.no_log = true;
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
    let out = Terminal::stdout();
    let err = Terminal::stderr();
    match parse(args) {
        Ok(Invocation::Help) => {
            println!("{}", styled_usage(out));
            EXIT_OK
        }
        Ok(Invocation::Hook(name)) => run_hook(&name, context),
        Err(UsageError(message)) => {
            eprintln!(
                "{} {message}\n\n{}",
                err.paint(Style::Failure, "oxide-shell:"),
                styled_usage(err)
            );
            print_json(
                out,
                Style::Failure,
                &json!({ "ok": false, "error": "usage", "detail": message }),
            );
            EXIT_USAGE
        }
        Ok(Invocation::Command(kind, options)) => execute(kind, &options, context, out, err),
    }
}

/// Runs a Claude Code hook. Never fails the tool call: unknown names and
/// unusable input print nothing and return [`EXIT_OK`].
fn run_hook(name: &str, context: &Context<'_>) -> i32 {
    if name != "claude-pre-tool-use" {
        eprintln!("oxide-shell: unknown hook '{name}'");
        return EXIT_OK;
    }
    let inherited = context.env.get(AGENT_PATH_VARIABLE);
    let rewriter = RtkRewriter::from_environment(|name| context.env.get(name));
    if let Some(response) =
        claude_hook::respond(std::io::stdin().lock(), inherited.as_deref(), &rewriter)
    {
        let _ = writeln!(std::io::stdout(), "{response}");
    }
    EXIT_OK
}

/// Usage text with the `usage:` heading in bold when `terminal` uses color.
fn styled_usage(terminal: Terminal) -> String {
    let (heading, rest) = USAGE.split_once('\n').unwrap_or((USAGE, ""));
    format!("{}\n{rest}", terminal.paint(Style::Header, heading))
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

fn execute(
    kind: CommandKind,
    options: &Options,
    context: &Context<'_>,
    out: Terminal,
    err: Terminal,
) -> i32 {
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
    let style = if ok { Style::Ok } else { Style::Failure };
    print_json(out, style, &Value::Object(output));
    for warning in &warnings {
        eprintln!("{}", err.paint(Style::Warn, warning));
    }
    if !ok {
        eprintln!(
            "{}",
            err.paint(
                Style::Failure,
                &format!("oxide-shell: {}: {}", kind.name(), report.detail)
            )
        );
    }
    if !options.no_log {
        write_log(kind, options, context, report.outcome, &report.detail, err);
    }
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
        Err(report) => return *report,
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
    let outcome = match ConfigurationService::new(context.codex).run(&shell, &home, dry_run) {
        Ok(outcome) => outcome,
        Err(error) => return Report::problem(configuration_outcome(&error), error.to_string()),
    };
    let plan = &outcome.plan;
    let target = plan
        .target
        .as_ref()
        .map_or_default(|target| target.display().to_string());
    let changed = plan.status.changed();
    let applied = changed && !dry_run.is_enabled();
    let diff = plan.content.as_deref().map_or_default(|content| {
        line_diff(
            plan.previous_content.as_deref().unwrap_or_default(),
            content,
        )
    });
    let backup = outcome
        .backup
        .as_ref()
        .map(|backup| backup.display().to_string());
    let detail = match (plan.status, applied, &backup) {
        (ConfigurationStatus::Configured, true, Some(backup)) => {
            format!("wrote {target}; backup {backup}")
        }
        (ConfigurationStatus::Configured, true, None) => {
            format!("wrote {target} (no previous file)")
        }
        (ConfigurationStatus::Configured, false, _) => format!("dry run: would change {target}"),
        (ConfigurationStatus::Unchanged, _, _) => format!("unchanged {target}"),
        (ConfigurationStatus::AgentAbsent | ConfigurationStatus::Unsupported, _, _) => {
            plan.summary.clone()
        }
    };
    let warnings = if plan.status == ConfigurationStatus::Unsupported && !dry_run.is_enabled() {
        vec![format!("warning: {}", plan.summary)]
    } else {
        Vec::new()
    };
    let mut output = Map::new();
    output.insert(
        "status".to_owned(),
        Value::String(plan.status.label().to_owned()),
    );
    output.insert("dry_run".to_owned(), Value::Bool(dry_run.is_enabled()));
    output.insert("target".to_owned(), Value::String(target));
    output.insert("changed".to_owned(), Value::Bool(changed));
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
    Report::ok(output, detail).with_warnings(warnings)
}

fn configure_claude(shell: &ShellPath, dry_run: DryRun, context: &Context<'_>) -> Report {
    // The environment value is set by the PowerShell installer; this command
    // validates it and merges the subagent hook into ~/.claude/settings.json.
    let Some(home) = home_directory(context.env) else {
        return Report::problem(
            Outcome::Failed,
            "cannot resolve the home directory: set USERPROFILE".to_owned(),
        );
    };
    let outcome = match ConfigurationService::new(context.claude).run(shell, &home, dry_run) {
        Ok(outcome) => outcome,
        Err(error) => {
            return Report::problem(configuration_outcome(&error), error.to_string());
        }
    };
    let target = outcome
        .plan
        .target
        .as_ref()
        .map_or_default(|target| target.display().to_string());
    let plan = &outcome.plan;
    let changed = plan.status.changed();
    let applied = changed && !dry_run.is_enabled();
    let backup = outcome
        .backup
        .as_ref()
        .map(|backup| backup.display().to_string());
    let detail = match (plan.status, applied, &backup) {
        (ConfigurationStatus::Configured, true, Some(backup)) => {
            format!("validated shell; wrote {target}; backup {backup}")
        }
        (ConfigurationStatus::Configured, true, None) => format!("validated shell; wrote {target}"),
        (ConfigurationStatus::Configured, false, _) => {
            format!("validated shell; dry run: would change {target}")
        }
        (ConfigurationStatus::Unchanged, _, _) => format!("validated shell; unchanged {target}"),
        (ConfigurationStatus::AgentAbsent | ConfigurationStatus::Unsupported, _, _) => {
            plan.summary.clone()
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
    let mut output = Map::new();
    output.insert(
        "status".to_owned(),
        Value::String(plan.status.label().to_owned()),
    );
    output.insert("dry_run".to_owned(), Value::Bool(dry_run.is_enabled()));
    output.insert("env".to_owned(), Value::Object(env));
    output.insert("target".to_owned(), Value::String(target));
    output.insert("changed".to_owned(), Value::Bool(changed));
    output.insert("applied".to_owned(), Value::Bool(applied));
    output.insert(
        "backup".to_owned(),
        backup.map_or(Value::Null, Value::String),
    );
    output.insert(
        "summary".to_owned(),
        Value::String(outcome.plan.summary.clone()),
    );
    Report::ok(output, detail)
}

const fn configuration_outcome(error: &ConfigurationError) -> Outcome {
    match error {
        ConfigurationError::InvalidShell(_)
        | ConfigurationError::Toml(_)
        | ConfigurationError::Json(_) => Outcome::Failed,
        ConfigurationError::Discovery(error) => discovery_outcome(error),
        ConfigurationError::Io { .. } | ConfigurationError::AgentProbe { .. } => Outcome::Error,
    }
}

fn verify(options: &Options, context: &Context<'_>) -> Report {
    let shell = match shell_path(options) {
        Ok(shell) => shell,
        Err(report) => return *report,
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

fn shell_path(options: &Options) -> Result<ShellPath, Box<Report>> {
    let path = options.shell.clone().unwrap_or_default();
    ShellPath::new(path)
        .map_err(|error| Box::new(Report::problem(Outcome::Failed, error.to_string())))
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
    err: Terminal,
) {
    let Some(log_dir) = log_directory(options, context.env) else {
        eprintln!(
            "{}",
            err.paint(
                Style::Warn,
                "oxide-shell: warning: no log directory (pass --log-dir or set USERPROFILE)"
            )
        );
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
            "{}",
            err.paint(
                Style::Warn,
                &format!(
                    "oxide-shell: warning: cannot write log in {}: {error}",
                    log_dir.display()
                )
            )
        );
    }
}

/// Prints the result object on stdout, painted with `style` when `terminal` uses color.
fn print_json(terminal: Terminal, style: Style, value: &Value) {
    println!("{}", terminal.paint(style, &value.to_string()));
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
