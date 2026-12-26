//! The tests of listening's methods on the user data, moved with them.

#[cfg(test)]
mod tests {

    mod se1 {
        use fix_store::userdata::UserData;
        use crate::listening_data::ListeningData;

        /// One weighs one.
        #[test]
        fn weighs() {
            assert_eq!(UserData::new(1).weight(), 1);
        }
    }
}
