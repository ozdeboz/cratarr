//! Crate listening.

/// The journal's weight, and a name's length.
pub fn run(j: &fix_store::journal::Journal, rows: &fix_store::journal::Rows<'_>) -> u32 {
    j.weight() + rows.length()
}
