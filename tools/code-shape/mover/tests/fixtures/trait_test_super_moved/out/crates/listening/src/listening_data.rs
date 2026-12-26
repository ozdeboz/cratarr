//! Listening's methods on the user data, as an extension trait the move made.
use fix_store::userdata::UserData;

/// A number, twice.
fn twice(x: u32) -> u32 {
    x * 2
}

/// The most a count weighs.
const LIMIT: u32 = 10;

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
        twice(self.weight()).min(LIMIT * 4)
    }
}

#[cfg(test)]
#[path = "listening_data_tests.rs"]
mod listening_data_tests;
