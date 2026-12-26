//! Crate a.
pub mod app;

/// Four, read through the app module.
pub fn four() -> u32 {
    crate::app::room::two() * 2
}
