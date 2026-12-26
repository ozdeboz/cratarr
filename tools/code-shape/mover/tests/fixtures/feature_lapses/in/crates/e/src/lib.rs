//! Crate e.

/// e's number.
pub fn last() -> u32 {
    9
}

#[cfg(test)]
mod tests {
    #[test]
    fn sums() {
        assert_eq!(fix_c::sum(), 6);
    }
}
