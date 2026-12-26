//! The hub.

/// The pace: production, staying.
pub const PACE: u32 = 3;

/// The hub: a count.
pub struct Hub(pub u32);

impl Hub {
    /// Doubled: production, staying, read by a test going.
    pub fn doubled(&self) -> u32 {
        self.0 * 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Staying.
    #[test]
    fn paces() {
        assert_eq!(PACE, 3);
    }
}
