//! What the trait's methods from `store`'s `userdata::words` read of their own file, as it held it.
use crate::listening_data::userdata::MARK;

/// A name in capitals, its spaces around it left out, marked.
pub(super) fn tidy(name: &str) -> String {
    name.trim().to_uppercase() + MARK
}

/// A shout's end, twice.
pub const TWICE: &str = "!!";
