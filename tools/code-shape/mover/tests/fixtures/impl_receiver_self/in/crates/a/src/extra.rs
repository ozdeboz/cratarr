//! Kind's extra methods: one building a kind, going to b's handle.
use crate::kind::Kind;

impl Kind {
    /// A kind of none.
    pub fn none(&self) -> Self {
        Self(0)
    }

    /// Thrice the kind.
    pub fn triple(&self) -> u32 {
        self.0 * 3
    }
}
