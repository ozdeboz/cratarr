//! Crate c.

/// a's one, and a number:
///
/// ```
/// # use fix_b::moving::Thing;
/// assert_eq!(fix_c::sum(Thing(2).0), 3);
/// assert_eq!(fix_c::sum(fix_b::moving::Thing(3).0), 4);
/// ```
pub fn sum(n: u32) -> u32 {
    fix_a::keep::one() + n
}
