//! Kind's extra methods: one going to b's handle, writing the kind.
use crate::kind::Kind;

impl Kind {
    /// Doubles the kind's number.
    pub fn double(&mut self) {
        self.n *= 2;
    }
}
