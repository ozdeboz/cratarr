//! The hub.

/// The hub: a count.
pub struct Hub(pub u32);

/// Test support, for the tests here and the crates' above.
pub mod testing {
    use super::Hub;
    use crate::names::TWO;

    /// A test's fixture: a count.
    pub struct Fx(pub u32);

    impl Fx {
        /// A fixture of one: following its users, a free fn.
        pub fn new() -> Fx {
            Fx(1)
        }

        /// Its hub: following its users, a free fn taking the fixture.
        pub fn hub(&self) -> Hub {
            Hub(self.0)
        }
    }

    /// Two: following its users as it is.
    pub fn by() -> u32 {
        TWO
    }

    /// A hub of one, staying.
    pub fn one() -> Hub {
        Hub(1)
    }
}
