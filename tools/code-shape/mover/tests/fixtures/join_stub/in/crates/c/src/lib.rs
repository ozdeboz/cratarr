//! Crate c.
use fix_a::app::import::matcher;
use fix_b::app::import::{Listened, into_history};

pub fn both() -> (usize, Listened) {
    (matcher().len(), into_history())
}
