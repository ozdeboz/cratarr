//! The hub.

#[cfg(test)]
mod tests {
    use fix_a::hub::Hub;
    use fix_a::hub::PACE;

    /// Going to b.
    #[test]
    fn doubles() {
        assert_eq!(Hub(PACE).doubled(), 6);
    }
}
