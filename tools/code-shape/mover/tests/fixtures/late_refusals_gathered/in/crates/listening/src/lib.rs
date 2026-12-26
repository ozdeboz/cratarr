//! Crate listening.

/// The user data's doubled weight.
pub fn run(ud: &fix_store::userdata::UserData) -> u32 {
    ud.doubled()
}

pub mod double_data;
pub mod listening_data;
