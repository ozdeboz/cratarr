//! The face: two names of one use the test helpers alone read, which the compiler says unread apart, one with no fix.

use fix_a::meter::{Scale, Spins};

/// What a meter spins on a scale: going to b.
pub fn spun(meter: &fix_a::meter::Meter, scale: &Scale) -> u32 {
    meter.spins() * scale.0
}
