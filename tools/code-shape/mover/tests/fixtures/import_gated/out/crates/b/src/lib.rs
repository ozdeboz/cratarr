//! Crate b.

pub mod dial;
pub mod face;
pub mod gauge;
/// Whether a meter of five is full on a scale of two.
pub fn five() -> bool {
    fix_a::gauge::full(&fix_a::meter::Level(5))
}
