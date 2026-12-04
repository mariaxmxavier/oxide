//! Adapters that implement application ports using Windows tools and files.
//!
//! May import `application`, `domain`, `std` and the allowed external crates.

pub mod log;
pub mod manifest;
pub mod platform;
pub mod reporter;
pub mod state;
pub mod tools;
