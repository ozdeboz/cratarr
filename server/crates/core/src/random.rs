//! Bytes from the operating system's random source, and bytes as text: the ids, tokens and secrets Cratarr makes.

/// `bytes` from the operating system's random source, in hex.
pub fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).expect("the operating system's random source");
    hex(&buf)
}

/// Bytes in hex, two lower-case digits each.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_hex_is_as_long_as_asked_and_never_the_same() {
        assert_eq!(hex(&[0, 10, 255]), "000aff", "two digits a byte, a zero first where it is small");
        let (a, b) = (random_hex(16), random_hex(16));
        assert!(a.len() == 32 && a.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)), "{a}");
        assert_ne!(a, b);
    }
}
