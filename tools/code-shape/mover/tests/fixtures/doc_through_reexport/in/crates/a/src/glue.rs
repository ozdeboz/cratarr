//! What settles.

/// A turn, a's.
pub struct Turn(pub u32);

/// Settles a turn, b's. Never without one:
///
/// ```compile_fail
/// let _ = fix_a::settle();
/// ```
///
/// Its twin compiles:
///
/// ```
/// let _ = fix_a::settle(&fix_a::Turn(1));
/// ```
pub fn settle(turn: &Turn) -> u32 {
    turn.0
}
