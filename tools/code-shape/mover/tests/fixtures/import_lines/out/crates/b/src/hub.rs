//! The hub.

use fix_c::prelude::*;
use fix_d::prelude::*;
use fix_e::prelude::*;

/// All of a count, by the traits: going to b.
pub fn all_of(count: u32) -> u32 {
    count.shown() + count.read() + count.spun()
}
