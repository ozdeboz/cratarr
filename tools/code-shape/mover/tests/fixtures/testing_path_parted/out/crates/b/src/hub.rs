//! The hub.

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use fix_a::hub::testing::stores;

    /// A service: going up to b by its row, calling the stores.
    pub fn service() -> u32 {
        stores() + 1
    }

    /// A served service: going up to b by its row, calling the service.
    pub fn served() -> u32 {
        service() * 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The served service, over the stores read through the testing module by path: going to b.
    #[test]
    fn served_over_stores() {
        assert_eq!(testing::served(), (fix_a::hub::testing::stores() + 1) * 2);
    }
}
