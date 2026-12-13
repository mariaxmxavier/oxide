//! Pure business vocabulary for the Oxide shell integration.
//!
//! This layer imports only `std`. It has no knowledge of files, processes,
//! TOML, JSON, or the command line.

pub mod agent_path;
pub mod agents;
pub mod checks;
pub mod commands;
pub mod environment;
pub mod execution;
pub mod tool_path;
