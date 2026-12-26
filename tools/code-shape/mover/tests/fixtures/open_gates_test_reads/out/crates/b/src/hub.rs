//! The hub.

use fix_a::meter::{cost, Meter};

/// A meter's reading and what it spent: going to b.
pub fn reading() -> u32 {
    Meter::open().read() + cost::spent()
}
