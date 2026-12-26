//! Listening's methods on the user data, as an extension trait the move made.
pub(crate) mod served;
#[cfg(test)]
use fix_store::request::On;
pub use crate::listening_data::served::{Held, held_of};
use fix_store::userdata::UserData;

/// What listening asks of the user data.
pub trait ListeningData {
    /// The name's length: listening's.
    fn name_len(&self) -> usize;

    /// The name's length: listening's.
    fn weight(&self) -> usize;

    /// The name, held: listening's.
    fn held(&self) -> String;

    /// The name, as held: listening's.
    fn as_held(&self) -> served::Held;
}

impl ListeningData for UserData {
    fn name_len(&self) -> usize {
        self.name.len()
    }

    fn weight(&self) -> usize {
        self.name.len()
    }

    fn held(&self) -> String {
        served::held_of(&self.name)
    }

    fn as_held(&self) -> served::Held {
        served::Held { name: self.name.clone() }
    }
}

#[cfg(test)]
mod tests;
