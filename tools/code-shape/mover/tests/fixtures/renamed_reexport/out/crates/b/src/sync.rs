//! What syncs, moving to b.

/// The sync step's number: one past the kept one's.
pub const OPEN: u32 = fix_a::keep::OPEN + 1;

/// A choice the sync makes.
pub enum Choice {
    /// The first.
    One,
    /// The second.
    Two,
}
