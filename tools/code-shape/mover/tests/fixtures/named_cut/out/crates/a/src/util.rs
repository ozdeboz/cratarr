//! a's utilities.

/// One, kept in a.
pub fn keep() -> u32 {
    1
}

#[cfg(test)]
mod keep_tests {
    use super::*;

    #[test]
    fn keep_is_one() {
        assert!(include_str!("util.rs").contains("fn keep("));
        assert_eq!(keep(), 1);
    }
}
