//! Kind's extra methods: two going to b's handle, one staying, and a note holding no unit.

impl crate::db::BDb {
    /// Twice n.
    pub fn double(&self, n: u32) -> u32 {
        n * 2
    }

    /// Twice n, by double.
    pub fn twice(&self, n: u32) -> u32 {
        Self::double(self, n)
    }
}
