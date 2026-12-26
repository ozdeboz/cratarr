//! Kind's extra methods: one going to b's handle, reading the kind.
use crate::kind::Kind;

impl Kind {
    /// The kind's number, doubled.
    pub fn double(&self) -> u32 {
        self.n * 2 + self.base()
    }

    /// Nothing added.
    fn base(&self) -> u32 {
        0
    }
}
