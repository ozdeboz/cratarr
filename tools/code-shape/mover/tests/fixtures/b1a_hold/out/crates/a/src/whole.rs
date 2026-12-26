//! Kind's size, bound for b's handle, and a name going to b.
use crate::kind::Kind;

impl Kind {
    /// The kind's size.
    pub fn size(&self) -> u32 {
        self.0
    }
}
