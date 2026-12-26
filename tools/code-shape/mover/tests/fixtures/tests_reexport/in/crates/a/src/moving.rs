//! A thing, moving to b, a tier above a.

/// A thing holding three, as a's number is.
pub struct Thing(pub u32);

impl Thing {
    /// The thing, made.
    pub fn made() -> Thing {
        Thing(3)
    }
}
