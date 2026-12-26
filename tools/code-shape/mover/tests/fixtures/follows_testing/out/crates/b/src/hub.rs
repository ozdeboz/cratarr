//! The hub.

/// Test support, for the tests here and the crates' above.
pub mod testing {
    use fix_a::hub::Hub;
    use fix_a::names::TWO;
    use fix_a::hub::testing::Fx;

    /// A fixture of one: following its users, a free fn.
    pub fn new() -> Fx {
        Fx(1)
    }

    /// Its hub: following its users, a free fn taking the fixture.
    pub fn hub(fx: &Fx) -> Hub {
        Hub(fx.0)
    }

    /// Two: following its users as it is.
    pub fn by() -> u32 {
        TWO
    }
}
