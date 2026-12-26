//! Crate b.

/// Whether a meter of five is full on a scale of two.
pub fn five() -> bool {
    fix_a::gauge::full(&fix_a::meter::Level(5))
}
