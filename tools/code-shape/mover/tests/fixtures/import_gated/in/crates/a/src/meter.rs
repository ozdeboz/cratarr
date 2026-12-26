//! The meter.

/// A meter: a count.
pub struct Meter(pub u32);

/// A level: how full a meter is.
pub struct Level(pub u32);

impl Level {
    /// Its count: its own, not a trait's.
    pub fn count(&self) -> u32 {
        self.0
    }

    /// Its spins: its own too.
    pub fn spins(&self) -> u32 {
        0
    }
}

/// A scale: what a count is times.
pub struct Scale(pub u32);

/// A mark on a meter.
pub struct Mark(pub u32);

/// What is read of a meter: a trait, seen only where its methods are called.
pub trait Reads {
    /// Its count.
    fn count(&self) -> u32;
}

/// What is spun of a meter: a trait too.
pub trait Spins {
    /// Its spins.
    fn spins(&self) -> u32 {
        0
    }
}

impl Spins for Meter {}

impl Reads for Meter {
    fn count(&self) -> u32 {
        self.0
    }
}
