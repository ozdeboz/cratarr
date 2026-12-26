//! Crate a.

pub mod util;

/// What a mark weighs.
pub trait Weigh {
    /// Its weight.
    const WEIGHT: u32;
}

/// The mark kept.
pub struct Kept;

impl Weigh for Kept {
    const WEIGHT: u32 = 1;
}
