//! The tests of crates's methods on the user data, moved with them.

#[cfg(test)]
mod tests {

    mod se1 {
        use fix_store::userdata::UserData;
        use crate::crates_data::CratesData;

        /// An unnamed one is left out.
        #[test]
        fn excludes() {
            assert!(UserData::new(1).excluded());
        }
    }
}
