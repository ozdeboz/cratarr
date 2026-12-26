//! What the trait's methods from `store`'s `userdata::words` read of their own file, as it held it.
use crate::listening_data::userdata::MARK;

/// A name in capitals, its spaces around it left out, marked.
pub(super) fn tidy(name: &str) -> String {
    name.trim().to_uppercase() + MARK
}

/// A thing shown as it is.
pub struct Shown<C>(pub C);

impl<C: std::fmt::Display> std::fmt::Display for Shown<C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
