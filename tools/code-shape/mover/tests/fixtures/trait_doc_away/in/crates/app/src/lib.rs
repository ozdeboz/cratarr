//! Crate app.

/// A journal's name as it is.
pub fn name(j: &fix_store::journal::Journal) -> &str {
    &j.name
}
