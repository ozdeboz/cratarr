//! Listening's methods on the user data, as an extension trait the move made.

#[cfg(test)]
use std::collections::BTreeSet;
use fix_store::userdata::UserData;

/// What listening asks of the user data.
pub trait ListeningData {
    /// The name's length and the count: listening's.
    fn weight(&self) -> u32;

    /// The weight, doubled: listening's.
    fn doubled(&self) -> u32;
}

impl ListeningData for UserData {
    fn weight(&self) -> u32 {
        self.name.len() as u32 + self.count()
    }

    fn doubled(&self) -> u32 {
        self.weight() * 2
    }
}

#[cfg(test)]
#[path = "listening_data_tests.rs"]
mod listening_data_tests;
