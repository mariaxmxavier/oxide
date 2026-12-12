//! Oxide's pinned RTK routing policy and command-free dispatch telemetry.

use std::path::{Path, PathBuf};

use crate::{ShellFd, commands::ExecutionContext, extensions::ShellExtensions};

/// RTK v1.3.0 executable roots from its pinned `src/discover/rules.rs` rewrite
/// table. RTK owns argument-level recognition and falls back to the original
/// command when a listed root has no applicable route. Project TOML filters
/// are intentionally excluded: the shell does not parse project configuration.
const SUPPORTED_COMMANDS: &[&str] = &[
    "ast-grep",
    "ansible-playbook",
    "aws",
    "biome",
    "brew",
    "bundle",
    "bun",
    "bunx",
    "cargo",
    "cat",
    "composer",
    "ctest",
    "curl",
    "deno",
    "diff",
    "df",
    "docker",
    "dotnet",
    "du",
    "ecs",
    "eslint",
    "fail2ban-client",
    "find",
    "gcloud",
    "gh",
    "git",
    "go",
    "golangci",
    "golangci-lint",
    "grep",
    "gt",
    "gradle",
    "gradlew",
    "gradlew.bat",
    "glab",
    "hadolint",
    "head",
    "helm",
    "iptables",
    "jest",
    "jq",
    "kubectl",
    "liquibase",
    "ls",
    "make",
    "markdownlint",
    "mix",
    "mvn",
    "mvnw",
    "mvnw.cmd",
    "mvnd",
    "mvnd.cmd",
    "mypy",
    "ng",
    "next",
    "nix",
    "npm",
    "npx",
    "oc",
    "php",
    "pip",
    "pip3",
    "ping",
    "pio",
    "playwright",
    "pnpm",
    "poetry",
    "pre-commit",
    "prettier",
    "ps",
    "psql",
    "pulumi",
    "quarto",
    "pytest",
    "python",
    "python3",
    "rails",
    "rake",
    "rg",
    "rspec",
    "rsync",
    "rubocop",
    "ruff",
    "shellcheck",
    "shopify",
    "sops",
    "sbt",
    "sqlfluff",
    "swift",
    "systemctl",
    "tail",
    "terraform",
    "tofu",
    "trunk",
    "tree",
    "tsc",
    "uv",
    "vitest",
    "wget",
    "wc",
    "yadm",
    "yamllint",
];

/// Selects the installed pinned RTK binary when the command and its shell I/O
/// context are safe for output transformation.
pub(crate) fn select(
    context: &ExecutionContext<'_, impl ShellExtensions>,
    command_name: &str,
    executable_path: &Path,
    argv0_override: Option<&str>,
) -> Option<PathBuf> {
    if is_disabled(context) {
        return None;
    }
    let rtk = std::env::var_os("OXIDE_RTK_PATH").map(PathBuf::from)?;
    if !rtk.is_absolute() || !rtk.is_file() || argv0_override.is_some() {
        return None;
    }
    if !is_supported(command_name)
        || is_shell_or_rtk(command_name)
        || !is_bare_command_name(command_name)
        || !same_executable_name(command_name, executable_path)
        || !has_standalone_standard_io(context)
    {
        return None;
    }
    Some(rtk)
}

/// Honors process- or shell-scoped raw-output opt-outs.
fn is_disabled(context: &ExecutionContext<'_, impl ShellExtensions>) -> bool {
    context
        .shell
        .env()
        .get_str("OXIDE_RTK", context.shell)
        .is_some_and(|value| is_false(value.as_ref()))
        || std::env::var("OXIDE_RTK").is_ok_and(|value| is_false(&value))
}

fn is_false(value: &str) -> bool {
    matches!(
        value.to_ascii_lowercase().as_str(),
        "0" | "false" | "off" | "no"
    )
}

/// Returns whether RTK v1.3.0 documents a direct route for this executable.
fn is_supported(command_name: &str) -> bool {
    let Some(name) = basename(command_name) else {
        return false;
    };
    SUPPORTED_COMMANDS.contains(&name.as_str())
        || (name.starts_with("python")
            && name[6..]
                .chars()
                .all(|character| character.is_ascii_digit() || character == '.')
            && name.len() > 6)
}

/// Resolves an executable's Windows-style basename and removes `.exe`.
fn basename(value: &str) -> Option<String> {
    let name = value.rsplit(['\\', '/']).next()?;
    let name = name
        .rsplit_once('.')
        .filter(|(_, extension)| extension.eq_ignore_ascii_case("exe"))
        .map_or(name, |(stem, _)| stem);
    (!name.is_empty()).then(|| name.to_ascii_lowercase())
}

/// RTK resolves the tool name through the inherited PATH, so only proxy bare
/// commands whose original resolution used that same lookup.
pub(crate) fn tool_name(command_name: &str) -> Option<String> {
    is_bare_command_name(command_name)
        .then(|| basename(command_name))
        .flatten()
}

fn is_bare_command_name(command_name: &str) -> bool {
    !command_name.contains(['\\', '/'])
}

/// Does not wrap the shell or RTK itself, avoiding proxy recursion.
fn is_shell_or_rtk(command_name: &str) -> bool {
    basename(command_name).is_some_and(|name| matches!(name.as_str(), "bash" | "sh" | "rtk"))
}

/// Reject aliases so RTK receives the same executable name Bash resolved.
fn same_executable_name(command_name: &str, executable_path: &Path) -> bool {
    let Some(command) = basename(command_name) else {
        return false;
    };
    let Some(executable) = executable_path
        .file_name()
        .and_then(|value| value.to_str())
        .and_then(basename)
    else {
        return false;
    };
    command == executable
}

/// Requires the host's original stdin/stdout/stderr and no extra descriptors.
/// Brush represents pipelines, redirects, here-documents and command
/// substitutions with Pipe, File or Stream variants, so those keep raw output.
fn has_standalone_standard_io(context: &ExecutionContext<'_, impl ShellExtensions>) -> bool {
    safe_descriptor_set(
        context
            .iter_fds()
            .map(|(fd, file)| (fd, file.is_original_stdio(fd), file.is_terminal())),
    )
}

fn safe_descriptor_set(fds: impl Iterator<Item = (ShellFd, bool, bool)>) -> bool {
    let mut seen = [false; 3];
    for (fd, original_stdio, is_terminal) in fds {
        let index = match fd {
            0 => 0,
            1 => 1,
            2 => 2,
            _ => return false,
        };
        if !original_stdio || is_terminal {
            return false;
        }
        seen[index] = true;
    }
    seen.into_iter().all(|present| present)
}

/// Describes one external dispatch for later completion telemetry.
pub(crate) struct DispatchTelemetry {
    mode: &'static str,
    started: std::time::Instant,
    trace_path: Option<PathBuf>,
}

impl DispatchTelemetry {
    /// Starts command-free duration measurement for one external dispatch.
    pub(crate) fn start(mode: &'static str) -> Self {
        Self {
            mode,
            started: std::time::Instant::now(),
            trace_path: std::env::var_os("OXIDE_TRACE_PATH")
                .filter(|path| !path.is_empty())
                .map(PathBuf::from),
        }
    }

    /// Appends the completed dispatch metrics without exposing its command or output.
    pub(crate) fn complete(self, exit_code: Option<i32>) {
        use std::io::Write as _;

        let Some(path) = self.trace_path else {
            return;
        };
        let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        else {
            return;
        };
        if std::fs::create_dir_all(parent).is_err() {
            return;
        }
        let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(path)
        else {
            return;
        };
        if file.lock().is_err() {
            return;
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let timestamp = format!("{}.{:03}Z", now.as_secs(), now.subsec_millis());
        let millis = u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let status = exit_code.map_or_else(|| "null".to_owned(), |code| code.to_string());
        let _ = writeln!(
            file,
            "{{\"schema_version\":1,\"ts\":\"{timestamp}\",\"component\":\"oxide-runtime\",\"event\":\"external_dispatch\",\"pid\":{},\"mode\":\"{}\",\"duration_ms\":{},\"exit_code\":{status}}}",
            std::process::id(),
            self.mode,
            millis,
        );
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        basename, is_shell_or_rtk, is_supported, safe_descriptor_set, same_executable_name,
        tool_name,
    };

    #[test]
    fn matches_supported_windows_command_names_case_insensitively() {
        assert!(is_supported("Git.EXE"));
        assert!(is_supported("C:\\tools\\cargo.exe"));
        assert!(is_supported("python3.12.exe"));
        assert!(is_supported("terraform.exe"));
        assert!(!is_supported("unknown-tool.exe"));
    }

    #[test]
    fn avoids_proxy_recursion_and_shell_wrapping() {
        assert!(is_shell_or_rtk("rtk.exe"));
        assert!(is_shell_or_rtk("C:\\oxide\\bash.exe"));
        assert!(is_shell_or_rtk("sh"));
        assert!(!is_shell_or_rtk("git"));
    }

    #[test]
    fn requires_the_resolved_executable_to_match_the_invoked_name() {
        assert!(same_executable_name("git", Path::new("C:\\tools\\git.exe")));
        assert!(!same_executable_name("g", Path::new("C:\\tools\\git.exe")));
        assert_eq!(basename("C:\\tools\\git.EXE").as_deref(), Some("git"));
    }

    #[test]
    fn uses_rtks_path_lookup_only_for_bare_command_names() {
        assert_eq!(tool_name("git.exe").as_deref(), Some("git"));
        assert_eq!(tool_name("git").as_deref(), Some("git"));
        assert_eq!(tool_name("C:\\tools\\git.exe"), None);
        assert_eq!(tool_name("./git"), None);
    }

    #[test]
    fn rejects_terminal_pipes_redirects_and_extra_descriptors() {
        assert!(safe_descriptor_set(
            [(0, true, false), (1, true, false), (2, true, false)].into_iter()
        ));
        assert!(!safe_descriptor_set(
            [(0, true, false), (1, true, true), (2, true, false)].into_iter()
        ));
        assert!(!safe_descriptor_set(
            [(0, true, false), (1, false, false), (2, true, false)].into_iter()
        ));
        assert!(!safe_descriptor_set(
            [(0, true, false), (1, true, false)].into_iter()
        ));
        assert!(!safe_descriptor_set(
            [
                (0, true, false),
                (1, true, false),
                (2, true, false),
                (3, true, false)
            ]
            .into_iter()
        ));
    }
}
