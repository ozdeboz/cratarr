//! The app's parts in this crate; the rest are above it (SPLIT-PLAN 5.2).

pub mod error;
pub mod excluded_artists;
pub mod library;
pub mod moment;
pub mod reach;
/// Real answers recorded once from the outside services, the stand-ins' answers checked against them (tests only).
#[cfg(any(test, feature = "test-utils"))]
pub mod recorded;
pub mod switches;
