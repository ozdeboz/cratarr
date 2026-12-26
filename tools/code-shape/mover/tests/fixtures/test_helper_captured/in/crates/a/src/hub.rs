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

#[cfg(test)]
mod tests {
    use super::*;

    /// The count the doubling test reads, and the tripling one in a format string.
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
        assert_eq!(doubled(&one()), 2);
    }

    /// Two tripled is six, said with the doubling test's count.
    #[test]
    fn triples() {
        assert_eq!(format!("{ONE}{}", tripled(&two())), "16");
    }
}
