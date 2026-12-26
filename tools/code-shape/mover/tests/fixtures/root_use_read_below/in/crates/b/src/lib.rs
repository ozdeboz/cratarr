//! Crate b.
use fix_a::{more, thing};
#[cfg(test)]
mod tests;

/// Five, by a's thing and more.
pub fn five() -> u32 {
    thing::far::go() + more::three()
}
