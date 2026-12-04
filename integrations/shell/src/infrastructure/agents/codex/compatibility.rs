//! Contract check for the `-lc` argv shape that Codex uses for its shell.

use crate::application::ports::execution::ContractCheck;
use crate::domain::checks::{Check, Expectation, StdoutMatch};

/// Verifies that the shell accepts `[shell, "-lc", script]`, the form Codex sends.
pub struct CodexArgvContract;

impl ContractCheck for CodexArgvContract {
    fn checks(&self) -> Vec<Check> {
        vec![Check {
            name: "codex-argv-lc",
            argv: vec!["-lc".to_owned(), "echo codex-argv".to_owned()],
            env: Vec::new(),
            stdin: Vec::new(),
            expectation: Expectation {
                exit_code: 0,
                stdout: StdoutMatch::Equals(b"codex-argv\n".to_vec()),
            },
        }]
    }
}
