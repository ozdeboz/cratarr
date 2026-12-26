//! a's utilities.
use fix_a::kind::Weigh;
use fix_a::kind::Kind;
use std::collections::BTreeMap;

/// A kind's weight, going to b.
pub fn go(k: &Kind) -> u32 {
    let mut m = BTreeMap::new();
    m.insert(1, k.weight());
    m[&1]
}
