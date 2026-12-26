//! Crate listening.
use crate::listening_data::ListeningData;

pub mod listening_data;
pub mod playing_data;
/// The user data's name, held.
pub fn hold(ud: &fix_store::userdata::UserData) -> String {
    ud.held()
}
