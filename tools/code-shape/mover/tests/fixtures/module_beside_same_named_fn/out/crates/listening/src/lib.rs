//! Crate listening.
pub mod listening_data;
mod tools;
pub use self::tools::tools;
use crate::listening_data::ListeningData;

/// The user data's doubled weight.
pub fn run(ud: &fix_store::userdata::UserData) -> u32 {
    ud.doubled()
}
