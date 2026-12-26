//! Crate c.
pub mod uses;

/// A's pace, from c.
pub fn pace() -> u32 {
    fix_a::PACE
}

#[cfg(test)]
mod tests {
    #[test]
    fn c_reads_the_tests_twin() {
        assert_eq!(fix_a::PACE, 0);
        assert_eq!(super::pace(), 0);
    }
}
