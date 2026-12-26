//! Listening's methods on the user data, as an extension trait the move made.
use fix_store::userdata::UserData;
use crate::listening_data::words::TWICE;

/// What listening asks of the user data.
pub trait PlayingData {
    /// The name, cheered: playing's.
    fn cheered(&self) -> String;
}

impl PlayingData for UserData {
    fn cheered(&self) -> String {
        self.name.clone() + TWICE
    }
}
