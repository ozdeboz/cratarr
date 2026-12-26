//! The hub.

/// Three, the hub.
pub fn hub() -> u32 {
    3
}

/// One, for tests.
#[cfg(any(test, feature = "test-utils"))]
pub fn place() -> u32 {
    1
}

/// Two, for tests.
#[cfg(any(test, feature = "test-utils"))]
pub mod busy {
    /// Two.
    pub fn two() -> u32 {
        2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hub's: staying.
    #[test]
    fn threes() {
        assert_eq!(hub() + place(), 4);
    }
}
