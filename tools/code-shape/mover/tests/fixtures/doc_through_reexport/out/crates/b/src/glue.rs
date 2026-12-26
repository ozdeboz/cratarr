//! What settles.
use fix_a::glue::Turn;

/// Settles a turn, b's. Never without one:
///
/// ```compile_fail
/// let _ = fix_b::glue::settle();
/// ```
///
/// Its twin compiles:
///
/// ```
/// let _ = fix_b::glue::settle(&fix_a::glue::Turn(1));
/// ```
pub fn settle(turn: &Turn) -> u32 {
    turn.0
}
