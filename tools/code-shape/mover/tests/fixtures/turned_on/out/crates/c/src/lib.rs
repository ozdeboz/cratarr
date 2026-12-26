//! Crate c.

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
