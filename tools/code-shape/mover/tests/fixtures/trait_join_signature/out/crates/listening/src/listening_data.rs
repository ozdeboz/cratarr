//! Listening's methods on the user data, as an extension trait the move made.
use fix_store::userdata::UserData;
use fix_store::userdata::Shout;

/// What listening asks of the user data.
pub trait ListeningData {
    /// The name's length and the count: listening's.
    fn weight(&self) -> u32;

    /// The weight, doubled: listening's.
    fn doubled(&self) -> u32;

    /// The name, shouted with its count: listening's.
    fn shouted(&self) -> Shout;
}

impl ListeningData for UserData {
    fn weight(&self) -> u32 {
        self.name.len() as u32 + self.count()
    }

    fn doubled(&self) -> u32 {
        self.weight() * 2
    }

    fn shouted(&self) -> Shout {
        Shout(self.name.to_uppercase() + &self.count().to_string())
    }
}
