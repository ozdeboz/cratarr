//! Crate listening.
use crate::listening_data::ListeningData;

pub mod listening_data;
/// The user data's weight.
pub fn run(ud: &fix_store::userdata::UserData) -> u32 {
    ud.weight()
}
