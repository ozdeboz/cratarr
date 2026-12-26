//! Crate c.
use fix_a::hub::testing::one;
use fix_b::hub::testing::by;

/// Three, and one.
pub fn three() -> u32 {
    by() + fix_b::hub::testing::hub(&fix_b::hub::testing::new()).0 + one().0
}
