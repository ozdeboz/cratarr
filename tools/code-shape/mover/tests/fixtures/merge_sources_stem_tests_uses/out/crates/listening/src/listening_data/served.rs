//! What the trait's methods from `store`'s `userdata::served` read of their own file, as it held it.

#[cfg(test)]
use fix_store::userdata::UserData;

/// What a held name ends with.
pub(super) const HELD: &str = " (held)";

#[cfg(test)]
mod tests {
    use crate::listening_data::ListeningData;
    use super::*;

    #[test]
    fn a_held_name_ends_held() {
        assert_eq!(UserData::new("Noor").held(), format!("Noor{HELD}"));
    }
}
