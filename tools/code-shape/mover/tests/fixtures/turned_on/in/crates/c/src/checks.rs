//! Checks, with a's helper in their tests.

/// Seven.
pub fn seven() -> u32 {
    7
}

#[cfg(test)]
mod tests {
    #[test]
    fn seven_is_as_helped() {
        assert_eq!(super::seven(), fix_a::helper());
    }
}
