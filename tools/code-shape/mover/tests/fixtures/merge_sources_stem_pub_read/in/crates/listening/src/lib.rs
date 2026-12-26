//! Crate listening.

/// The user data's name, held.
pub fn hold(ud: &fix_store::userdata::UserData) -> String {
    ud.held()
}

/// A name, held as the user data holds one.
pub fn hold_name(name: &str) -> String {
    fix_store::userdata::served::held_of(name)
}
