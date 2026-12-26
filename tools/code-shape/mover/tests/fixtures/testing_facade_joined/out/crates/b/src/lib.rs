//! Crate b.
pub mod calc;
pub mod hub;

#[cfg(test)]
mod top_tests {
    /// b's testing one, by its path from the crate's root.
    #[test]
    fn reads_testing() {
        assert_eq!(crate::hub::testing::one() + fix_a::hub::kept(), 5);
    }
}
