//! An old step.
pub mod inner;

/// The step.
pub fn step() -> u32 {
    inner::one() + crate::util::keep()
}
