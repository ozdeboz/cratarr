//! Listening's methods on the user data, as an extension trait the move made.
use fix_store::userdata::UserData;

/// The weight of some user data: listening's.
pub fn weight_of(ud: &UserData) -> u32 {
    ud.weight()
}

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
