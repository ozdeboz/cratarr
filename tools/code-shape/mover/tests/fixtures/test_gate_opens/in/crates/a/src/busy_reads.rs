//! Waits, for tests: of c, a crate the tests alone depend on.

/// Seven, c's.
pub fn waits() -> u32 {
    fix_c::seven()
}
