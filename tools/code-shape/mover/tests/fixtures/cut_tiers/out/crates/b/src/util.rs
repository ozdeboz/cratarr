//! a's utilities.

/// Two, going to b.
pub fn go() -> u32 {
    2
}

#[cfg(test)]
mod tests {
    use super::*;
    use fix_a::util::keep;

    #[test]
    fn both() {
        assert_eq!(keep() + go(), 3);
    }
}
