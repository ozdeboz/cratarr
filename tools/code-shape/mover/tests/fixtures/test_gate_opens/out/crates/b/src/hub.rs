//! The hub.

#[cfg(test)]
mod tests {
    use fix_a::hub::place;

    /// What a's tests alone compile, read above: going to b.
    #[test]
    fn ones() {
        assert_eq!(place() + fix_a::hub::busy::two() + fix_a::busy_reads::waits(), 10);
    }
}
