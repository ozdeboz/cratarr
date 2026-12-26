//! Crate d: c's pace.

/// C's pace.
pub fn d_pace() -> u32 {
    fix_c::pace()
}

#[cfg(test)]
mod tests {
    #[test]
    fn no_pace_in_ds_tests() {
        assert_eq!(super::d_pace(), 0);
    }
}
