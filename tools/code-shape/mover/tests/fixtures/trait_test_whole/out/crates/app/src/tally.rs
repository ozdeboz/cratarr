//! The tally.

/// Three, the tally.
pub fn tally() -> u32 {
    3
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tally is three.
    #[test]
    fn tallies() {
        assert_eq!(tally(), 3);
    }
}
