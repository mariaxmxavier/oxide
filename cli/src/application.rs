//! Application layer: ports, steps and the install service.
//!
//! Imports `domain` and `thiserror`. Nothing here touches the OS directly; every
//! effect goes through a port in [`ports`].

pub mod ports;
pub mod services;
pub mod steps;
