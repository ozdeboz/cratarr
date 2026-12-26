//! a's mixed things.

/// Kept in a: an outside crate derives it.
#[derive(odd_derive::Odd)]
pub struct Kept;

/// Two, going to b.
pub fn go() -> u32 {
    2
}
