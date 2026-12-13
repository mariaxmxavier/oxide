//! Entry points: translate process arguments into application service calls.
//!
//! May import every other layer; nothing imports `entrypoints`.

pub mod claude_doctor;
pub mod cli;
pub mod codex_doctor;
pub mod mcp_server;
