//! The hub.
use fix_a::hub::Hub;

/// The count, doubled: going to b.
pub fn doubled(hub: &Hub) -> u32 {
    hub.0 * 2
}

#[cfg(test)]
mod tests {
    use super::*;
    use fix_a::hub::Hub;
    use fix_a::hub::busy;

    /// The count the doubling test reads: going with it.
    const ONE: u32 = 1;

    /// A hub of the doubling test's count: going with it.
    fn one() -> Hub {
        Hub(ONE)
    }

    /// One doubled is two.
    #[test]
    fn doubles() {
        assert_eq!(doubled(&one()), busy::two());
    }
}
