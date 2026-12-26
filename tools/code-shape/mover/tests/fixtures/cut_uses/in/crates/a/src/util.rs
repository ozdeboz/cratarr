//! a's utilities.
use crate::kind::Weigh;
use crate::kind::{Kind, Other};
use std::collections::BTreeMap;

/// The other's number, kept in a.
pub fn keep(o: &Other) -> u32 {
    o.0
}

/// A kind's weight, going to b.
pub fn go(k: &Kind) -> u32 {
    let mut m = BTreeMap::new();
    m.insert(1, k.weight());
    m[&1]
}
