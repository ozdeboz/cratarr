//! Crate listening.

/// The user data's weight.
pub fn run(ud: &fix_store::userdata::UserData) -> u32 {
    ud.weight()
}
