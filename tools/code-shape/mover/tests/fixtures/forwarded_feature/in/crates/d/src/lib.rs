//! Crate d.

/// d's number.
pub fn top() -> u32 {
    9
}

#[cfg(test)]
mod tests {
    #[test]
    fn adds() {
        assert_eq!(fix_c::sum() + fix_e::own(), 8);
    }
}
