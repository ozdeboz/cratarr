//! Kind's extra methods: two going to b's handle, one staying, and a note holding no unit.
use crate::kind::Kind;

impl Kind {
    // A note, staying with the type: it names nothing in the file.
    crate::note!(kept with Kind);

    /// Thrice the kind.
    pub fn triple(&self) -> u32 {
        self.0 * 3
    }
}
