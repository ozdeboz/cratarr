//! Crate b.

pub mod hub;
/// Both names, one after the other.
pub fn both(e: &fix_a::hub::Ended, k: &fix_a::hub::Kind) -> String {
    let a = crate::hub::ended_as_str(e);
    let b = crate::hub::kind_as_str(k);
    [a, b].concat()
}
