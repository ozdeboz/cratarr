//! Crate listening.
use crate::listening_data::ListeningData;

pub mod listening_data;
pub mod playing_data;
/// The user data's doubled weight.
pub fn run(ud: &fix_store::userdata::UserData) -> u32 {
    ud.doubled()
}

/// The user data's name, shouted.
pub fn shout(ud: &fix_store::userdata::UserData) -> String {
    ud.shouted()
}
