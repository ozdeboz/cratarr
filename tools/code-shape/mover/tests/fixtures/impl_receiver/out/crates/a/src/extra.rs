//! Kind's extra methods: two going to b's handle, one staying.
use crate::kind::Kind;

impl Kind {
    /// Thrice the kind.
    pub fn triple(&self) -> u32 {
        self.0 * 3
    }
}
