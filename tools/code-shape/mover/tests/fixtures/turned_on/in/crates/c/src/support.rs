//! Support for the tests of crates above: a's helper, doubled.

/// A's helper, doubled.
pub fn helped() -> u32 {
    fix_a::helper() * 2
}
