//! Crate c.
use fix_a::source;

/// The inner source's number, twice.
pub fn twice() -> u32 {
    source::inner::number() * 2
}
