//! Crate app.
use fix_listening::listening_data::ListeningData;

/// The user data's weight, with listening's run.
pub fn both(ud: &fix_store::userdata::UserData) -> u32 {
    ud.weight() + fix_listening::run(ud)
}

/// Test support, for the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    // Shared with the crates above: what only this crate's tests call is idle there.
    #![cfg_attr(not(test), allow(dead_code))]
    use fix_listening::listening_data::ListeningData;

    /// The weight of a user data of a count.
    pub fn weight_of(count: u32) -> u32 {
        fix_store::userdata::UserData::new(count).weight()
    }
}
