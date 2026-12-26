//! The tally.

/// Three, the tally.
pub fn tally() -> u32 {
    3
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::userdata::UserData;

    /// The tally is three.
    #[test]
    fn tallies() {
        assert_eq!(tally(), 3);
    }

    /// One's weight, doubled.
    #[test]
    fn doubles() {
        assert_eq!(UserData::new(1).doubled(), 2);
    }
}
