//! An old step, deleted: the only reader of work's helper outside work.

/// The helper's number, doubled.
pub fn step() -> u32 {
    crate::work::helper() * 2
}
