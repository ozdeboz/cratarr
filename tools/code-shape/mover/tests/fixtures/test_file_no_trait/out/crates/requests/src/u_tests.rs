//! A source's rounds, tested in a file of their own.

#[cfg(test)]
mod rounds {
    use fix_store::count::next;

    /// Two rounds from `n`.
    fn twice(n: u32) -> u32 {
        next(next(n))
    }

    #[test]
    fn one_goes_on() {
        assert_eq!(twice(1), 3);
    }
}
