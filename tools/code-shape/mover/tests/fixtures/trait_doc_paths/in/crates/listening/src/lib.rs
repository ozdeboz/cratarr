//! Crate listening.

/// The weight of a journal.
pub fn run(j: &fix_store::journal::Journal) -> u32 {
    j.weight(&fix_store::view::View { width: 2 })
}
