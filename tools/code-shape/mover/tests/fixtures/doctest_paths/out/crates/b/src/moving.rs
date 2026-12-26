//! A thing, moving to b.

/// A thing, by its number:
///
/// ```
/// let t = fix_b::moving::Thing(1);
/// assert_eq!(t.0, 1);
/// ```
///
/// A number is no thing:
///
/// ```compile_fail
/// let t: fix_b::moving::Thing = 1;
/// ```
pub struct Thing(pub u32);
