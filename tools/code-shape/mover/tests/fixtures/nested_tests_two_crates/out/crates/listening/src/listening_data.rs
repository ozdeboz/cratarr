//! Listening's methods on the user data, as an extension trait the move made.
use fix_store::userdata::UserData;

/// What listening asks of the user data.
pub trait ListeningData {
    /// The count: listening's.
    fn weight(&self) -> u32;
}

impl ListeningData for UserData {
    fn weight(&self) -> u32 {
        self.count
    }
}

#[cfg(test)]
#[path = "listening_data_tests.rs"]
mod listening_data_tests;
