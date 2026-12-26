//! The hub.

/// The hub: a count.
pub struct Hub(pub u32);

impl Hub {
    /// The count, doubled.
    pub fn doubled(&self) -> u32 {
        self.0 * 2
    }
}

impl Hub {
    /// The count, doubled, plus one: lifted to b.
    pub fn total(&self) -> u32 {
        self.doubled() + 1
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// One doubled is two.
    #[test]
    fn doubles() {
        assert_eq!(Hub(1).doubled(), 2);
    }

    /// One's total is three.
    #[test]
    fn totals() {
        assert_eq!(Hub(1).total(), 3);
    }

    /// Two doubled is four.
    #[test]
    fn doubles_two() {
        assert_eq!(Hub(2).doubled(), 4);
    }
}
