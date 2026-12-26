//! The hub.

/// Three, the hub.
pub fn hub() -> u32 {
    3
}

/// One, for tests.
#[cfg(test)]
pub fn place() -> u32 {
    1
}

/// Two, for tests.
#[cfg(test)]
pub mod busy {
    /// Two.
    pub fn two() -> u32 {
        2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a's tests alone compile, read above: going to b.
    #[test]
    fn ones() {
        assert_eq!(place() + crate::hub::busy::two() + crate::busy_reads::waits(), 10);
    }

    /// The hub's: staying.
    #[test]
    fn threes() {
        assert_eq!(hub() + place(), 4);
    }
}
