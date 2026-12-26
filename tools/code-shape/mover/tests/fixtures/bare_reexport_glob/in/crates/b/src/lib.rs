//! Crate b.
pub fn two() -> u32 {
    2
}

#[cfg(test)]
mod tests {
    use fix_a::steps::*;

    /// The kept step through a's steps, and the sync's choice they re-export: both read by the glob.
    #[test]
    fn kept_and_chosen() {
        assert_eq!(KEEP, 3);
        assert!(matches!(Choice::One, Choice::One));
    }
}
