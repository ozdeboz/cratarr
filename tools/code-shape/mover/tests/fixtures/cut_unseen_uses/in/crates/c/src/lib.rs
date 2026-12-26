//! Crate c.
use fix_a::util::keep;

pub fn three() -> u32 {
    keep() + fix_a::util::go() + fix_a::util::two() + fix_a::util::read().len() as u32
}
