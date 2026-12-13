//! Adapters that implement application ports using Windows, Brush, Codex, and Claude specifics.
//!
//! May import `application`, `domain`, `std`, and the allowed external crates.

pub mod agents;
pub mod doctor;
pub mod mcp;
pub mod platform;
pub mod rtk;
pub mod shell;
pub mod terminal;
