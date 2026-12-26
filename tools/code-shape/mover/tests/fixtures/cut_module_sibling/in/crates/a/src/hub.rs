//! The hub.

/// The hub: a count.
pub struct Hub(pub u32);

/// The count, doubled: going to b.
pub fn doubled(hub: &Hub) -> u32 {
    hub.0 * 2
}

/// The count, tripled: staying.
pub fn tripled(hub: &Hub) -> u32 {
    hub.0 * 3
}

/// The counts the tests read.
pub mod busy {
    /// Two.
    pub fn two() -> u32 {
        2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The count the doubling test reads: going with it.
    const ONE: u32 = 1;

    /// A hub of the doubling test's count: going with it.
    fn one() -> Hub {
        Hub(ONE)
    }

    /// A hub of two, for the tripling test: staying.
    fn two() -> Hub {
        Hub(2)
    }

    /// One doubled is two.
    #[test]
    fn doubles() {
        assert_eq!(doubled(&one()), busy::two());
    }

    /// Two tripled is six.
    #[test]
    fn triples() {
        assert_eq!(tripled(&two()), 6);
    }
}
