//! Crate store.
pub mod userdata;

/// The user data's weight, read in the store.
pub fn weight_of(ud: &userdata::UserData) -> u32 {
    ud.weight_in_store()
}
