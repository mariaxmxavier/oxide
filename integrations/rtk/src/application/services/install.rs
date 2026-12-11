//! Install and status flows for the pinned rtk release.
//!
//! Each step produces a [`StepReport`]. The first failed step ends the run.
//! Nothing is deleted: a hash mismatch fails the step and leaves the files as they are.

use crate::application::ports::Ports;
use crate::domain::layout::RtkLayout;
use crate::domain::pin::RtkPin;

/// Options for [`RtkService::install`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstallOptions {
    /// Report the planned steps without writing anything.
    pub dry_run: bool,
    /// Run `rtk init -g` for Claude Code and Codex after the binary is installed.
    pub configure_agents: bool,
}

/// Outcome of one step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepResult {
    /// The step ran and succeeded.
    Ok,
    /// The step was not needed because its result already exists.
    AlreadyDone,
    /// Dry run: the step would run.
    Planned,
    /// The step failed; the message says why.
    Failed(String),
}

/// One numbered step in a report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepReport {
    /// 1-based step number.
    pub number: usize,
    /// Total number of steps in this run.
    pub total: usize,
    /// Short human-readable step name.
    pub name: &'static str,
    /// Outcome of the step.
    pub result: StepResult,
}

/// One install step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Download,
    VerifyArchive,
    Extract,
    InstallExe,
    ClaudeHook,
    CodexHook,
    VerifyBinary,
}

impl Step {
    /// Name printed for the step.
    fn name(self) -> &'static str {
        match self {
            Self::Download => "download zip",
            Self::VerifyArchive => "verify sha256",
            Self::Extract => "extract zip",
            Self::InstallExe => "install rtk.exe",
            Self::ClaudeHook => "configure Claude Code hook",
            Self::CodexHook => "configure Codex hook",
            Self::VerifyBinary => "verify rtk",
        }
    }
}

/// Installs and checks the pinned rtk release.
pub struct RtkService<'a> {
    pin: RtkPin,
    layout: RtkLayout,
    ports: Ports<'a>,
}

impl<'a> RtkService<'a> {
    /// Creates a service for one pinned release and install layout.
    #[must_use]
    pub fn new(pin: RtkPin, layout: RtkLayout, ports: Ports<'a>) -> Self {
        Self { pin, layout, ports }
    }

    /// Runs the install steps in order, stopping at the first failure.
    #[must_use]
    pub fn install(&self, options: InstallOptions) -> Vec<StepReport> {
        let mut steps = vec![
            Step::Download,
            Step::VerifyArchive,
            Step::Extract,
            Step::InstallExe,
        ];
        if options.configure_agents {
            steps.extend([Step::ClaudeHook, Step::CodexHook]);
        }
        steps.push(Step::VerifyBinary);
        let total = steps.len();
        let mut reports = Vec::with_capacity(total);
        for (index, step) in steps.into_iter().enumerate() {
            let result = if options.dry_run {
                self.plan(step)
            } else {
                self.execute(step)
            };
            let failed = matches!(result, StepResult::Failed(_));
            reports.push(StepReport {
                number: index + 1,
                total,
                name: step.name(),
                result,
            });
            if failed {
                break;
            }
        }
        reports
    }

    /// Checks, without writing, that rtk is installed and reports the pinned version.
    #[must_use]
    pub fn status(&self) -> Vec<StepReport> {
        let total = 2;
        let exe_result = if self.ports.fs.exists(&self.layout.exe) {
            StepResult::Ok
        } else {
            StepResult::Failed(format!("{} not found", self.layout.exe.display()))
        };
        let exe_failed = matches!(exe_result, StepResult::Failed(_));
        let mut reports = vec![StepReport {
            number: 1,
            total,
            name: "exe present",
            result: exe_result,
        }];
        if !exe_failed {
            let version_result = match self.check_version() {
                Ok(()) => StepResult::Ok,
                Err(reason) => StepResult::Failed(reason),
            };
            reports.push(StepReport {
                number: 2,
                total,
                name: "version matches pin",
                result: version_result,
            });
        }
        reports
    }

    /// Describes what a real run would do, without running any step.
    fn plan(&self, step: Step) -> StepResult {
        match step {
            Step::Download if self.archive_is_current() => StepResult::AlreadyDone,
            _ => StepResult::Planned,
        }
    }

    /// Runs one step and converts its outcome into a result.
    fn execute(&self, step: Step) -> StepResult {
        let outcome = match step {
            Step::Download => self.download(),
            Step::VerifyArchive => self.verify_archive(),
            Step::Extract => self.extract(),
            Step::InstallExe => self.install_exe(),
            Step::ClaudeHook => self.run_init(&["init", "-g", "--auto-patch"]),
            Step::CodexHook => self.run_init(&["init", "-g", "--codex"]),
            Step::VerifyBinary => self.verify_binary(),
        };
        outcome.unwrap_or_else(StepResult::Failed)
    }

    /// True when the cached zip exists and its hash matches the pin.
    fn archive_is_current(&self) -> bool {
        self.ports.fs.exists(&self.layout.zip)
            && self
                .ports
                .downloader
                .sha256(&self.layout.zip)
                .is_ok_and(|hash| hash == self.pin.sha256)
    }

    fn download(&self) -> Result<StepResult, String> {
        if self.archive_is_current() {
            return Ok(StepResult::AlreadyDone);
        }
        self.ports
            .fs
            .create_dir_all(&self.layout.cache_dir)
            .map_err(|error| error.to_string())?;
        self.ports
            .downloader
            .download(&self.pin.url, &self.layout.zip)
            .map_err(|error| error.to_string())?;
        Ok(StepResult::Ok)
    }

    fn verify_archive(&self) -> Result<StepResult, String> {
        let actual = self
            .ports
            .downloader
            .sha256(&self.layout.zip)
            .map_err(|error| error.to_string())?;
        if actual == self.pin.sha256 {
            Ok(StepResult::Ok)
        } else {
            Err(format!(
                "sha256 mismatch for {}: expected {}, got {actual}",
                self.layout.zip.display(),
                self.pin.sha256
            ))
        }
    }

    fn extract(&self) -> Result<StepResult, String> {
        self.ports
            .fs
            .create_dir_all(&self.layout.extract_dir)
            .map_err(|error| error.to_string())?;
        self.ports
            .archive
            .extract(&self.layout.zip, &self.layout.extract_dir)
            .map_err(|error| error.to_string())?;
        Ok(StepResult::Ok)
    }

    fn install_exe(&self) -> Result<StepResult, String> {
        let source = self.layout.extract_dir.join(&self.pin.exe);
        if !self.ports.fs.exists(&source) {
            return Err(format!("{} not found after extraction", source.display()));
        }
        self.ports
            .fs
            .create_dir_all(&self.layout.bin_dir)
            .map_err(|error| error.to_string())?;
        self.ports
            .fs
            .copy(&source, &self.layout.exe)
            .map_err(|error| error.to_string())?;
        Ok(StepResult::Ok)
    }

    /// Runs `rtk init` with the given arguments; a non-zero exit code fails the step.
    fn run_init(&self, args: &[&str]) -> Result<StepResult, String> {
        let output = self
            .ports
            .runner
            .run(&self.layout.exe, args)
            .map_err(|error| error.to_string())?;
        if output.code == 0 {
            Ok(StepResult::Ok)
        } else {
            Err(format!(
                "rtk {} exited {}: {}",
                args.join(" "),
                output.code,
                last_line(&output.lines)
            ))
        }
    }

    fn verify_binary(&self) -> Result<StepResult, String> {
        self.check_version()?;
        let gain = self
            .ports
            .runner
            .run(&self.layout.exe, &["gain"])
            .map_err(|error| error.to_string())?;
        if gain.code == 0 {
            Ok(StepResult::Ok)
        } else {
            Err(
                "`rtk --version` matches but `rtk gain` fails: the installed rtk is probably \
                 the wrong one (Rust Type Kit)"
                    .to_owned(),
            )
        }
    }

    /// Checks that `rtk --version` succeeds and prints `rtk <pinned version>`.
    fn check_version(&self) -> Result<(), String> {
        let output = self
            .ports
            .runner
            .run(&self.layout.exe, &["--version"])
            .map_err(|error| error.to_string())?;
        let first = output.lines.first().map_or("", String::as_str);
        if output.code == 0
            && first.starts_with("rtk ")
            && first.contains(self.pin.version.as_str())
        {
            Ok(())
        } else {
            Err(format!(
                "expected rtk {} from --version, got: {first}",
                self.pin.version
            ))
        }
    }
}

/// Last captured line of a process, or a placeholder when it printed nothing.
fn last_line(lines: &[String]) -> &str {
    lines.last().map_or("(no output)", String::as_str)
}
