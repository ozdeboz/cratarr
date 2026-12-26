//! Crate app.
use fix_listening::listening_data::ListeningData;

pub mod app_data;
/// The user data's weight, with listening's run.
pub fn both(ud: &fix_store::userdata::UserData) -> u32 {
    ud.weight() + fix_listening::run(ud)
}
