//! Crate c.
pub fn twos() -> Vec<u32> {
    vec![fix_a::serve::foo::foo(), fix_a::serve::foo::foo()]
}

#[cfg(test)]
mod tests {
    #[test]
    fn two() {
        assert_eq!(fix_a::serve::foo::foo(), 2);
        assert!(fix_a::serve::foo::named().ends_with('2'));
    }
}
