//! `oxide-shell mcp`: the `oxide-bash` MCP stdio server. Reads JSON-RPC requests from stdin and
//! writes responses to stdout; diagnostics go to stderr only.

use std::env;
use std::io;

use crate::infrastructure::agents::claude::hook::CommandRewriter;
use crate::infrastructure::mcp;
use crate::infrastructure::platform::windows::environment::home_dir;
use crate::infrastructure::rtk::RtkRewriter;

/// Serves MCP requests until stdin closes. Returns the process exit code.
#[must_use]
pub fn run() -> i32 {
    let rewriter = RtkRewriter::from_environment(|name| env::var(name).ok());
    let rewriter: &dyn CommandRewriter = &rewriter;
    let stdin = io::stdin();
    let stdout = io::stdout();
    match mcp::serve(
        stdin.lock(),
        stdout.lock(),
        &home_dir().join(".oxide"),
        rewriter,
    ) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("oxide-shell mcp: {error}");
            1
        }
    }
}
