//! A kind, staying in a.

/// A kind.
pub struct Kind {
    /// Its number.
    n: u32,
}

impl Kind {
    /// Its `n`, read by a handle's method (an accessor the move made).
    pub fn n(&self) -> u32 {
        self.n
    }
}
