//! Crate c.

/// The inner source's number, twice.
pub fn twice() -> u32 {
    fix_b::source::inner::number() * 2
}
