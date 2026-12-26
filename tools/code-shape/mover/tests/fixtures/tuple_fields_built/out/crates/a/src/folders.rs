//! The folders.

/// A moving count.
pub struct Moving(pub u32);

impl Moving {
    /// The count.
    pub fn count(&self) -> u32 {
        self.0
    }
}
