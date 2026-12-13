//! Agent-specific adapters.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::application::ports::configuration::ConfigurationError;
use crate::domain::commands::Agent;
use crate::infrastructure::platform::windows::processes::{self, ProcessOutput};

pub mod claude;
pub mod codex;

/// Runs the first of `programs` that `PATH` resolves, outside the directory of this executable.
///
/// Windows also searches the directory of the running executable before `PATH`. That directory
/// holds Oxide's own `codex.exe` PATH shim, which would be probed in place of the real agent and
/// exits 127 when no real Codex is installed. Resolving the program here keeps the shim out.
fn run_agent_probe(
    agent: Agent,
    programs: &[&str],
    args: &[String],
    cwd: &Path,
    env: &[(String, String)],
) -> Result<Option<ProcessOutput>, ConfigurationError> {
    let Some(program) = resolve_probe_program(
        programs,
        std::env::var_os("PATH").as_deref(),
        own_directory().as_deref(),
    ) else {
        return Ok(None);
    };
    processes::run(&program, args, cwd, env, &[], &[])
        .map(Some)
        .map_err(|error| ConfigurationError::AgentProbe {
            agent: agent.name(),
            reason: format!("cannot run {}: {error}", program.display()),
        })
}

fn own_directory() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
}

/// Finds the first program in `programs` on `path`, skipping `exclude`.
///
/// A name without an extension resolves to `<name>.exe`, as Windows does for `CreateProcess`, so
/// an extensionless npm shell script beside `codex.cmd` is never picked.
fn resolve_probe_program(
    programs: &[&str],
    path: Option<&OsStr>,
    exclude: Option<&Path>,
) -> Option<PathBuf> {
    let path = path?;
    programs.iter().find_map(|program| {
        let file_name = if Path::new(program).extension().is_some() {
            (*program).to_owned()
        } else {
            format!("{program}.exe")
        };
        std::env::split_paths(path)
            .filter(|dir| !exclude.is_some_and(|skip| same_directory(dir, skip)))
            .map(|dir| dir.join(&file_name))
            .find(|candidate| candidate.is_file())
    })
}

fn same_directory(left: &Path, right: &Path) -> bool {
    match (std::fs::canonicalize(left), std::fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => left == right,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::resolve_probe_program;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("oxide-probe-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap_or_else(|error| unreachable!("{error}"));
            Self(root)
        }

        fn dir(&self, name: &str) -> PathBuf {
            let dir = self.0.join(name);
            fs::create_dir_all(&dir).unwrap_or_else(|error| unreachable!("{error}"));
            dir
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn touch(dir: &Path, file: &str) {
        fs::write(dir.join(file), b"stub").unwrap_or_else(|error| unreachable!("{error}"));
    }

    fn path_of(dirs: &[&Path]) -> std::ffi::OsString {
        std::env::join_paths(dirs).unwrap_or_else(|error| unreachable!("{error}"))
    }

    #[test]
    fn skips_the_oxide_shim_directory_and_finds_the_real_launcher() {
        let scratch = Scratch::new("skips-shim");
        let oxide_bin = scratch.dir("oxide-bin");
        let real = scratch.dir("real");
        touch(&oxide_bin, "codex.exe");
        touch(&real, "codex.exe");
        let path = path_of(&[&oxide_bin, &real]);

        let found = resolve_probe_program(&["codex", "codex.cmd"], Some(&path), Some(&oxide_bin));

        assert_eq!(found, Some(real.join("codex.exe")));
    }

    #[test]
    fn only_the_oxide_shim_present_resolves_to_nothing() {
        let scratch = Scratch::new("only-shim");
        let oxide_bin = scratch.dir("oxide-bin");
        touch(&oxide_bin, "codex.exe");
        let path = path_of(&[&oxide_bin]);

        let found = resolve_probe_program(&["codex", "codex.cmd"], Some(&path), Some(&oxide_bin));

        assert_eq!(found, None);
    }

    #[test]
    fn extensionless_npm_script_is_not_a_codex_launcher() {
        let scratch = Scratch::new("npm-script");
        let npm = scratch.dir("npm");
        touch(&npm, "codex");
        let path = path_of(&[&npm]);

        let found = resolve_probe_program(&["codex", "codex.cmd"], Some(&path), None);

        assert_eq!(found, None);
    }

    #[test]
    fn falls_back_to_the_cmd_launcher_when_no_exe_exists() {
        let scratch = Scratch::new("cmd-launcher");
        let npm = scratch.dir("npm");
        touch(&npm, "codex.cmd");
        let path = path_of(&[&npm]);

        let found = resolve_probe_program(&["codex", "codex.cmd"], Some(&path), None);

        assert_eq!(found, Some(npm.join("codex.cmd")));
    }
}
