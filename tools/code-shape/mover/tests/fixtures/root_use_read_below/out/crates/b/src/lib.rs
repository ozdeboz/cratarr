//! Crate b.
#[cfg(test)]
use fix_a::thing;
use fix_a::more;
#[cfg(test)]
mod tests;

/// Five, by a's thing and more.
pub fn five() -> u32 {
    fix_c::far::go() + more::three()
}
