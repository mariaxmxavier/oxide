use super::{CodexConfigurator, merge_shell_path};
use crate::application::ports::configuration::{AgentConfigurator, ConfigurationError};
use crate::domain::environment::ShellPath;

const SHELL: &str = r"C:\Program Files\Oxide\bash.exe";

fn merged(existing: &str) -> String {
    merge_shell_path(existing, SHELL).unwrap_or_else(|error| unreachable!("{error}"))
}

fn shell_path_of(document: &str) -> Option<String> {
    let parsed: toml_edit::DocumentMut = document
        .parse()
        .unwrap_or_else(|error| unreachable!("{error}"));
    parsed["windows"]["shell_path"].as_str().map(str::to_owned)
}
mod applying_and_backups;
mod capability;
mod fixtures;
mod merge;
mod planning;
pub(crate) use self::fixtures::{FixedClock, fixture};
