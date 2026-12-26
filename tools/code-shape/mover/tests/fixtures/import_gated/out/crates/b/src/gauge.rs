//! The gauge.

use fix_a::meter::Reads;
use fix_a::meter::{Level, Mark, Meter, Scale};

/// The level of a meter on a scale, past a mark: going to b.
pub fn level_of(meter: &Meter, scale: &Scale, mark: &Mark) -> Level {
    Level(meter.count() * scale.0 + mark.0)
}
