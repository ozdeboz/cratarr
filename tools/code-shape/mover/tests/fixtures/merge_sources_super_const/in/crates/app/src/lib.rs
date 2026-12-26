//! Crate app.

/// The user data's weight and its cheer.
pub fn both(ud: &fix_store::userdata::UserData) -> (usize, String) {
    (ud.weight(), ud.cheered())
}
