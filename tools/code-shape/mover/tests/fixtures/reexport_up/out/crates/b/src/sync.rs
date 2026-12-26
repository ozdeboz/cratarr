//! Choices, moving to b, a tier above a.

/// One of two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// The first.
    One,
    /// The second.
    Two,
}

/// A choice and its number.
pub type Pick = (Choice, u32);

/// The choice a number makes: a's own number's is the first.
pub fn of(n: u32) -> Choice {
    if n == fix_a::keep::stay() { Choice::One } else { Choice::Two }
}
