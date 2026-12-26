//! Crate c.
use fix_a::util::keep;

pub fn three() -> u32 {
    keep() + fix_b::util::go().len() as u32
}
