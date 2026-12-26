//! The dial: methods of a type's own named as the traits' it imports, so the compiler says a trait unread only by the
//! types, one at a time and with no fix.

use crate::meter::{Level, Reads, Spins};

/// What a dial shows of a meter, spun: going to b.
pub fn shown(meter: &crate::meter::Meter) -> u32 {
    meter.count() + meter.spins()
}

/// Whether a level is none: staying.
pub fn none(level: &Level) -> bool {
    level.count() + level.spins() == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_of_nothing_is_none() {
        assert!(none(&Level(crate::meter::Meter(0).count())));
    }
}
