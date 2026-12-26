//! Crate app.
use fix_listening::listening_data::ListeningData;

/// The user data's weight, with listening's run.
pub fn both(ud: &fix_store::userdata::UserData) -> u32 {
    ud.weight() + fix_listening::run(ud)
}

#[cfg(test)]
mod tests {
    #[test]
    fn both_reads_a_tidied_name() {
        assert_eq!(super::both(&fix_listening::listening_data::userdata::testing::tidied(" ab ")), 6);
    }
}
