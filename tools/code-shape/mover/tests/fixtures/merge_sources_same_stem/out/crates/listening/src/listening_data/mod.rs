//! Listening's methods on the user data, as an extension trait the move made.
use fix_store::userdata::UserData;

mod notes_words;
mod userdata;
mod userdata_words;
/// What listening asks of the user data.
pub trait ListeningData {
    /// The name's length and the count: listening's.
    fn weight(&self) -> u32;

    /// The weight, doubled: listening's.
    fn doubled(&self) -> u32;

    /// The name's first letter, noted: listening's.
    fn noted(&self) -> String;

    /// The name, shouted with its count and its weight: listening's.
    fn shouted(&self) -> String;
}

impl ListeningData for UserData {
    fn weight(&self) -> u32 {
        userdata::tidy(&self.name) + self.count()
    }

    fn doubled(&self) -> u32 {
        self.weight() * 2
    }

    fn noted(&self) -> String {
        notes_words::tidy(&self.name)
    }

    fn shouted(&self) -> String {
        userdata_words::tidy(&self.name) + &(self.count() + self.weight()).to_string() + userdata::MARK
    }
}
