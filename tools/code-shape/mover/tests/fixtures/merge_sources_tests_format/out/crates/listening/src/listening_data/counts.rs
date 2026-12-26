//! What the trait's methods from `store`'s `userdata::counts` read of their own file, as it held it.

/// What a count is tripled by.
pub(super) const BASE: u32 = 3;

/// A count by the base.
pub(super) fn by_base(n: u32) -> u32 {
    n * BASE
}
