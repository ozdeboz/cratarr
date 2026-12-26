//! a's utilities.

/// One, kept in a.
pub fn keep() -> u32 {
    1
}

/// Two, going to b.
pub fn go() -> u32 {
    2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both() {
        assert_eq!(keep() + go(), 3);
    }
}
