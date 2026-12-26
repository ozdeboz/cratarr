//! Listening's methods on the user data, as an extension trait the move made.
use fix_store::userdata::UserData;

/// What listening asks of the user data.
pub trait ListeningData {
    /// Its `count`, read by a handle's method (an accessor the move made).
    fn count(&self) -> &u32;

    /// The name's length and the count: listening's.
    fn weight(&self) -> u32;

    /// The weight, doubled: listening's.
    fn doubled(&self) -> u32;
}

impl ListeningData for UserData {
    fn count(&self) -> &u32 {
        &self.count_field()
    }

    fn weight(&self) -> u32 {
        self.name.len() as u32 + self.count_field()
    }

    fn doubled(&self) -> u32 {
        self.weight() * 2
    }
}
