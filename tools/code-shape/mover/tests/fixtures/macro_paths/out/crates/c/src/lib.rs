//! Crate c.
pub fn twos() -> Vec<u32> {
    vec![fix_b::serve::foo::foo(), fix_b::serve::foo::foo()]
}

#[cfg(test)]
mod tests {
    #[test]
    fn two() {
        assert_eq!(fix_b::serve::foo::foo(), 2);
        assert!(fix_b::serve::foo::named().ends_with('2'));
    }
}
