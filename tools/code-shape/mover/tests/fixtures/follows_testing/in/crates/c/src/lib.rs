//! Crate c.
use fix_a::hub::testing::{Fx, by, one};

/// Three, and one.
pub fn three() -> u32 {
    by() + Fx::new().hub().0 + one().0
}
