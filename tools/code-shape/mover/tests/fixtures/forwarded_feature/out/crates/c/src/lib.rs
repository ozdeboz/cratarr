//! Crate c.
pub mod next;
pub mod parts;

/// a's number and b's.
pub fn sum() -> u32 {
    fix_a::base() + fix_b::own()
}

#[cfg(test)]
mod tests {
    #[test]
    fn sums() {
        assert_eq!(super::sum(), 1 + fix_b::own());
    }
}
