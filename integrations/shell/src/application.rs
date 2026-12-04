//! Application layer: ports (traits) and the services that sequence them.
//!
//! May import `domain`, `std`, `thiserror`. Must not import infrastructure,
//! entrypoints, `serde`, `serde_json`, or `toml_edit`.

pub mod ports;
pub mod services;
