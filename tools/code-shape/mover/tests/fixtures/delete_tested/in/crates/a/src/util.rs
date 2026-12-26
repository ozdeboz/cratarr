//! a's utilities.

/// One, kept.
pub fn keep() -> u32 {
    1
}

/// Two, deleted.
pub fn old() -> u32 {
    2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_is_one() {
        assert_eq!(keep(), 1);
    }

    #[test]
    fn old_is_two() {
        assert_eq!(old(), 2);
    }

    #[test]
    fn old_is_keep_and_one() {
        assert_eq!(old(), keep() + 1);
    }
}
