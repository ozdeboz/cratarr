//! How loud, as the store says it.

/// A level, in decibels.
pub struct Level {
    pub db: u32,
}

/// The loudest the store goes.
pub fn loudest() -> u32 {
    9
}

/// Which way a voice goes.
pub enum Tone {
    Up,
}
