//! a's utilities.

/// Two, going to b.
pub fn go() -> u32 {
    2
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A helper of go's test.
    fn twice(n: u32) -> u32 {
        n * 2
    }

    #[test]
    fn go_is_two() {
        assert_eq!(twice(go()), 4);
    }
}
