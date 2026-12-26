//! Crate listening.

/// The user data's doubled weight.
pub fn run(ud: &fix_store::userdata::UserData) -> u32 {
    ud.doubled()
}

/// A tally's plays, doubled.
pub fn twice(t: &fix_store::tally::Tally) -> u32 {
    t.twice()
}
