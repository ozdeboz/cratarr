//! Kind's extra method, every unit of it moving to b.
use crate::kind::Kind;

impl Kind {
    /// Twice the kind.
    pub fn double(&self) -> u32 {
        self.0 * 2
    }
}
