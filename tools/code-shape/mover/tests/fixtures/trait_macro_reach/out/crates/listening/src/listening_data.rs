//! Listening's methods on the user data, as an extension trait the move made.
use fix_store::userdata::UserData;
use crate::userdata::loud;

/// What listening asks of the user data.
pub trait ListeningData {
    /// The name, shouted with its count: listening's.
    fn shouted(&self) -> String;
}

impl ListeningData for UserData {
    fn shouted(&self) -> String {
        loud!(self.name) + &self.count().to_string()
    }
}
