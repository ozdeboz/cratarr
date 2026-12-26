//! A's pace, read.

/// A's pace, and one.
pub fn paced() -> u32 {
    fix_a::PACE + 1
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_test_reads_the_tests_twin() {
        assert_eq!(fix_a::PACE, 0);
        assert_eq!(super::paced(), 1);
    }
}
