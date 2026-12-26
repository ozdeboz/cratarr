//! The dial: methods of a type's own named as the traits' it imports, so the compiler says a trait unread only by the
//! types, one at a time and with no fix.

use fix_a::meter::{Reads, Spins};

/// What a dial shows of a meter, spun: going to b.
pub fn shown(meter: &fix_a::meter::Meter) -> u32 {
    meter.count() + meter.spins()
}
