//! The hub.

/// The hub: a count.
pub struct Hub(pub u32);

/// Test support, for the tests here and the crates' above.
pub mod testing {
    use super::Hub;

    /// A test's fixture: a count.
    pub struct Fx(pub u32);

    /// A hub of one, staying.
    pub fn one() -> Hub {
        Hub(1)
    }
}
