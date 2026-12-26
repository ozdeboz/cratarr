//! Crate b.
pub mod sync;
pub fn chosen() -> crate::sync::Choice {
    crate::sync::of(fix_a::keep::stay())
}
