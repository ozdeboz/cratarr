//! Kinds, staying in a.

/// A kind.
pub struct Kind(pub u32);

/// Another kind.
pub struct Other(pub u32);

/// A kind's weight.
pub trait Weigh {
    /// Its weight.
    fn weight(&self) -> u32;
}

impl Weigh for Kind {
    fn weight(&self) -> u32 {
        self.0
    }
}
