//! Crate app.
use fix_listening::listening_data::ListeningData;
use fix_listening::playing_data::PlayingData;

/// The user data's weight and its cheer.
pub fn both(ud: &fix_store::userdata::UserData) -> (usize, String) {
    (ud.weight(), ud.cheered())
}
