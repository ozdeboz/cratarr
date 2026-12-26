//! Kind's extra methods: two going to b's handle, one staying, and a note holding no unit.
use crate::kind::Kind;

impl Kind {
    /// Twice n.
    pub fn double(&self, n: u32) -> u32 {
        n * 2
    }

    // A note, staying with the type: it names nothing in the file.
    crate::note!(kept with Kind);

    /// Twice n, by double.
    pub fn twice(&self, n: u32) -> u32 {
        Self::double(self, n)
    }

    /// Thrice the kind.
    pub fn triple(&self) -> u32 {
        self.0 * 3
    }
}
