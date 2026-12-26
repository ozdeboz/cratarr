//! a's utilities.

/// One, kept.
pub fn keep() -> u32 {
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_is_one() {
        assert_eq!(keep(), 1);
    }
}
