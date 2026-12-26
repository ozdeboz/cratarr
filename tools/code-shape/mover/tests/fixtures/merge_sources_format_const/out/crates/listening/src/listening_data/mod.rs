//! Listening's methods on the user data, as an extension trait the move made.
mod served;
use fix_store::userdata::UserData;
use crate::listening_data::served::HELD;

/// What listening asks of the user data.
pub trait ListeningData {
    /// The name's length: listening's.
    fn weight(&self) -> usize;

    /// The name, held: listening's.
    fn held(&self) -> String;
}

impl ListeningData for UserData {
    fn weight(&self) -> usize {
        self.name.len()
    }

    fn held(&self) -> String {
        format!("{}{HELD}", self.name)
    }
}
