//! What the trait's methods from `store`'s `userdata` read of their own file, as it held it.

/// What a shout ends with.
pub(super) const MARK: &str = "!";

/// A name's length, its spaces around it left out.
pub(super) fn tidy(name: &str) -> u32 {
    identity(name.trim().len() as u32)
}

use std::convert::identity;
