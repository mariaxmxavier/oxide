//! Adapters that implement application ports using Windows tools and the pinned manifest.
//!
//! May import `application`, `domain`, `std`, and `thiserror`.

pub mod filesystem;
pub mod manifest;
pub mod process;
pub mod tools;
