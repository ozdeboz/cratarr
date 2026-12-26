//! Crate crates.

/// Whether the user data is left out and weighs anything.
pub fn both(ud: &fix_store::userdata::UserData) -> bool {
    ud.excluded() && fix_listening::run(ud) > 0
}
