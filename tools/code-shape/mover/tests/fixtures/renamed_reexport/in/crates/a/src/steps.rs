//! The steps, by the names the top gives them.

/// A step, by its number.
pub struct Step(pub u32);

pub use crate::keep::OPEN as KEEP;
pub use crate::sync::Choice as Pick;
pub use crate::sync::OPEN as SYNC;
