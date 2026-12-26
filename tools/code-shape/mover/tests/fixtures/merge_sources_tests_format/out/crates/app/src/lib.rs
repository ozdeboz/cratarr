//! Crate app.
use fix_listening::listening_data::ListeningData;

/// The user data's weight, with listening's run.
pub fn both(ud: &fix_store::userdata::UserData) -> u32 {
    ud.weight() + fix_listening::run(ud)
}

#[cfg(test)]
mod tests {
    /// Three's weight and listening's run of it.
    #[test]
    fn both_of_three() {
        assert_eq!(super::both(&fix_listening::listening_data::testing::three()), 9);
    }
}
