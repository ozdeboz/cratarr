//! The hub.

/// A count, staying.
pub fn count() -> u32 {
    1
}

/// Test support, for the tests here and the crates' above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    /// The stores for tests: staying, by a row of its own.
    pub fn stores() -> u32 {
        nothing() + count()
    }

    /// An opening of nothing: no row; the stores alone call it.
    pub fn nothing() -> u32 {
        0
    }

    /// A service: going up to b by its row, calling the stores.
    pub fn service() -> u32 {
        stores() + 1
    }

    /// A served service: going up to b by its row, calling the service.
    pub fn served() -> u32 {
        service() * 2
    }
}
