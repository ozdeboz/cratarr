//! Crate c.
pub mod checks;
#[cfg(any(test, feature = "test-utils"))]
pub mod support;

/// A's pace, from c.
pub fn pace() -> u32 {
    fix_a::PACE
}

#[cfg(test)]
mod tests {
    #[test]
    fn no_pace_in_cs_tests() {
        assert_eq!(super::pace(), 0);
    }
}
