//! Kind's extra methods: one going to b's handle, reading the kind.

impl crate::db::BDb {
    /// The kind's number, doubled.
    pub fn double(&self) -> u32 {
        self.kind.n() * 2 + self.kind.base()
    }
}
