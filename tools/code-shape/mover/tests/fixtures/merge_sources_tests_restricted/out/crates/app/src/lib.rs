//! Crate app.
use fix_listening::listening_data::ListeningData;

/// The user data's weight.
pub fn both(ud: &fix_store::userdata::UserData) -> usize {
    ud.weight()
}
