//! Application layer: ports (traits) and the services that sequence them.
//!
//! May import `domain`, `std`, `thiserror`. Must not import infrastructure
//! or entrypoints.

pub mod ports;
pub mod services;
