//! The hub.

/// The pace: production, staying.
pub const PACE: u32 = 3;

/// The hub: a count.
pub struct Hub(pub u32);

impl Hub {
    /// Doubled: production, staying, read by a test going.
    fn doubled(&self) -> u32 {
        self.0 * 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Going to b.
    #[test]
    fn doubles() {
        assert_eq!(Hub(PACE).doubled(), 6);
    }

    /// Staying.
    #[test]
    fn paces() {
        assert_eq!(PACE, 3);
    }
}
