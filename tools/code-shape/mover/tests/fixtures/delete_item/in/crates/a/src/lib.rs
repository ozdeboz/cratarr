//! Crate a.
use std::collections::BTreeMap;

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

/// An old mark, deleted with the impl naming it.
pub struct Old(pub BTreeMap<u32, u32>);

impl Weigh for Old {
    const WEIGHT: u32 = 2;
}
