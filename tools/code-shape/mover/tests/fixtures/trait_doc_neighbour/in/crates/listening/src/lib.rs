//! Crate listening.

/// The journal's weight.
pub fn run(j: &fix_store::journal::Journal) -> u32 {
    j.weight()
}
