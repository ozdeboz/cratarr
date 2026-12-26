//! A user of the utilities, by a glob.

/// Three: one and two.
pub fn both() -> u32 {
    use crate::util::*;
    kept() + gone()
}
