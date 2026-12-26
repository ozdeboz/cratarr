//! The moving file: its library names d and an outside clock; its test helper d's helper; its tests e, the clock's
//! switch for tests and its own helper.
use clock::now;

/// A stamp.
pub fn stamp() -> u64 {
    now() + u64::from(fix_d::base())
}

/// A test helper, for the tests of the crates above.
#[cfg(any(test, feature = "test-utils"))]
pub fn stamp_for_tests() -> u32 {
    fix_d::helper()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps() {
        clock::pause();
        assert_eq!(fix_e::sample() + stamp_for_tests(), 7);
        assert!(stamp() > 0);
    }
}
