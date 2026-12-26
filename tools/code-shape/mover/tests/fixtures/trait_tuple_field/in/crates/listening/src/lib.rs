//! Crate listening.

/// A name's length.
pub fn run(name: &str) -> u32 {
    fix_store::journal::rows(name).length()
}
