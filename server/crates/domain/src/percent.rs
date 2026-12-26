//! A value as one part of an address, percent-encoded: one rule for every address Cratarr makes, its own and those it asks.

/// Every byte but a letter, a digit, `-`, `.`, `_` and `~` percent-encoded.
pub fn encoded(value: &str) -> String {
    value.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_but_the_unreserved_is_encoded_byte_by_byte() {
        assert_eq!(encoded("Bjørn Torske"), "Bj%C3%B8rn%20Torske");
        assert_eq!(encoded("a/b?c&d=e-._~9"), "a%2Fb%3Fc%26d%3De-._~9");
    }
}
