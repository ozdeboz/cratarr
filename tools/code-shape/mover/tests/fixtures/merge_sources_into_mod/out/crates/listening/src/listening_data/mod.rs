//! What listening reads of the user data.
mod userdata;
mod words;
use fix_store::userdata::UserData;

/// What listening asks of the user data.
pub trait ListeningData {
    /// Whether listening is ready for it.
    fn ready(&self) -> bool;

    /// The name's length and the count: listening's.
    fn weight(&self) -> u32;

    /// The weight, doubled: listening's.
    fn doubled(&self) -> u32;

    /// The name, shouted with its count and its weight: listening's.
    fn shouted(&self) -> String;
}

impl ListeningData for UserData {
    fn ready(&self) -> bool {
        true
    }

    fn weight(&self) -> u32 {
        userdata::tidy(&self.name) + self.count()
    }

    fn doubled(&self) -> u32 {
        self.weight() * 2
    }

    fn shouted(&self) -> String {
        words::tidy(&self.name) + &(self.count() + self.weight()).to_string() + userdata::MARK
    }
}
