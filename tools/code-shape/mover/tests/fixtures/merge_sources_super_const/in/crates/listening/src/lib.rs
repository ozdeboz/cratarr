//! Crate listening.

/// The user data's name, held.
pub fn hold(ud: &fix_store::userdata::UserData) -> String {
    ud.held()
}
