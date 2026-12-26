//! The hub.

/// What a copy lacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lack {
    Nothing,
    Short,
}

impl Lack {
    /// Whether a copy lacking it is copied: lifted to b.
    pub fn copies(&self) -> bool {
        *self != Lack::Short
    }
}
