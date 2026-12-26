//! The hub.

#[cfg(test)]
mod tests {
    use fix_a::hub::testing::three;

    /// Three's, read above: going to b.
    #[test]
    fn ones() {
        assert_eq!(three(), 3);
    }
}
