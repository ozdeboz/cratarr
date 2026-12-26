//! Crate listening.
mod tools;
pub use self::tools::tools;

/// The user data's doubled weight.
pub fn run(ud: &fix_store::userdata::UserData) -> u32 {
    ud.doubled()
}
