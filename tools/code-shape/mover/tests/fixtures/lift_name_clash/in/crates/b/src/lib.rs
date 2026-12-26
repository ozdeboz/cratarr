//! Crate b.

/// Both names, one after the other.
pub fn both(e: &fix_a::hub::Ended, k: &fix_a::hub::Kind) -> String {
    let a = e.as_str();
    let b = k.as_str();
    [a, b].concat()
}
