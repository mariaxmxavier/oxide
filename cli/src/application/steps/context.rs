//! Per-run context shared by every step: the resolved layout, the repository root read at
//! most once, and helpers that run child processes and hash files through the ports.

use std::cell::OnceCell;
use std::path::{Path, PathBuf};

use crate::application::ports::Ports;
use crate::application::ports::runner::CommandSpec;
use crate::application::ports::state::Scratch;
use crate::domain::layout::Layout;
use crate::domain::options::Options;

/// Step-scoped state.
pub struct Context<'a> {
    /// Ports used by the steps.
    pub ports: &'a Ports<'a>,
    /// Options of this run.
    pub options: &'a Options,
    /// Resolved install layout (`--home`, `--local-app-data` or the environment).
    pub layout: Layout,
    /// Resolved Codex configuration directory: `CODEX_HOME` when set and `--home` is not given,
    /// otherwise `<home>/.codex`.
    pub codex_home: PathBuf,
    repo_root: OnceCell<PathBuf>,
}

impl<'a> Context<'a> {
    /// Resolves the layout from the overrides, falling back to `USERPROFILE` and `LOCALAPPDATA`,
    /// and the Codex directory from `CODEX_HOME`, falling back to `<home>/.codex`. `--home`
    /// ignores `CODEX_HOME`.
    ///
    /// # Errors
    /// Returns a message naming the missing variable or flag.
    pub fn new(ports: &'a Ports<'a>, options: &'a Options) -> Result<Self, String> {
        let home = match &options.home {
            Some(home) => home.clone(),
            None => env_dir(ports, "USERPROFILE", "--home")?,
        };
        let local_app_data = match &options.local_app_data {
            Some(dir) => dir.clone(),
            None => env_dir(ports, "LOCALAPPDATA", "--local-app-data")?,
        };
        let layout = Layout {
            home: std::path::absolute(home).map_err(text)?,
            local_app_data: std::path::absolute(local_app_data).map_err(text)?,
        };
        // `--home` redirects every path into another profile, so an inherited `CODEX_HOME`
        // must not lead back to the real Codex configuration.
        let codex_home = match ports
            .env
            .process_var("CODEX_HOME")
            .filter(|v| options.home.is_none() && !v.is_empty())
        {
            Some(dir) => std::path::absolute(dir).map_err(text)?,
            None => layout.home.join(".codex"),
        };
        Ok(Self {
            ports,
            options,
            layout,
            codex_home,
            repo_root: OnceCell::new(),
        })
    }

    /// Repository root (nearest `[workspace]` above the working directory), found once.
    ///
    /// # Errors
    /// Returns the manifest error when no repository root is found.
    pub fn repo_root(&self) -> Result<&Path, String> {
        if let Some(root) = self.repo_root.get() {
            return Ok(root.as_path());
        }
        let root = self.ports.manifests.repo_root().map_err(text)?;
        Ok(self.repo_root.get_or_init(|| root).as_path())
    }

    /// Refuses reparse points below the profile or the Codex directory before any owned path is
    /// accessed. A path under neither root is refused.
    ///
    /// # Errors
    /// Returns the state error for a reparse point, or a message for a path outside both roots.
    pub fn check_path(&self, path: &Path) -> Result<(), String> {
        let root = [&self.layout.home, &self.codex_home]
            .into_iter()
            .find(|root| path.starts_with(root))
            .ok_or_else(|| {
                format!(
                    "{} is outside the profile and the Codex home",
                    path.display()
                )
            })?;
        self.ports.state.check_path(root, path).map_err(text)
    }

    /// Hashes an existing file; `None` when it is absent. A read failure is an error.
    ///
    /// # Errors
    /// Returns the tool error when an existing file cannot be hashed.
    pub fn digest_if_exists(&self, path: &Path) -> Result<Option<String>, String> {
        if self.ports.fs.exists(path) {
            self.sha256(path).map(Some)
        } else {
            Ok(None)
        }
    }

    /// Runs a child process, collecting its output lines and forwarding each to `on_line`.
    ///
    /// # Errors
    /// Returns a message only when the process cannot start.
    pub fn run(
        &self,
        spec: &CommandSpec,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<(i32, Vec<String>), String> {
        let mut lines = Vec::new();
        let code = self
            .ports
            .runner
            .run(spec, &mut |line: &str| {
                lines.push(line.to_owned());
                on_line(line);
            })
            .map_err(text)?;
        Ok((code, lines))
    }

    /// Lowercase SHA-256 of `path`.
    ///
    /// # Errors
    /// Returns the tool error when the file cannot be read.
    pub fn sha256(&self, path: &Path) -> Result<String, String> {
        self.ports.downloader.sha256(path).map_err(text)
    }

    /// Creates a private scratch directory that is removed when the guard drops.
    ///
    /// # Errors
    /// Returns the I/O error when the directory cannot be created.
    pub fn scratch(&self) -> Result<Box<dyn Scratch>, String> {
        self.ports.state.scratch().map_err(text)
    }
}

/// Reads an environment variable that must name a directory.
fn env_dir(ports: &Ports<'_>, var: &str, flag: &str) -> Result<PathBuf, String> {
    ports
        .env
        .process_var(var)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| format!("{var} is not set; pass {flag}"))
}

/// Builds a child process spec without a shell.
#[must_use]
pub fn command(program: &str, args: Vec<String>, cwd: Option<PathBuf>) -> CommandSpec {
    CommandSpec {
        program: program.to_owned(),
        args,
        cwd,
        env: Vec::new(),
        inherit_stdio: false,
    }
}

/// Converts any displayable error into the `String` used by step bodies.
#[must_use]
pub fn text<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}
