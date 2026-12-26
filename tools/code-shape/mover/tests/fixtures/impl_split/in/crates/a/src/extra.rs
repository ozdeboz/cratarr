//! Kind's extra methods, one moving to b, the other staying.
use crate::kind::Kind;

impl Kind {
    /// Twice the kind.
    pub fn double(&self) -> u32 {
        self.0 * 2
    }

    /// Thrice the kind.
    pub fn triple(&self) -> u32 {
        self.0 * 3
    }
}
