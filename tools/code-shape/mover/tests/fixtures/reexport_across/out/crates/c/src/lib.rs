//! Crate c.
pub use fix_b::sync::Choice;

/// The second choice and its number.
pub fn picked() -> fix_b::sync::Pick {
    (Choice::Two, 2)
}
