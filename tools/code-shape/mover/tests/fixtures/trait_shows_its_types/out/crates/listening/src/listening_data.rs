//! Listening's methods on the user data, as an extension trait the move made.
use fix_store::userdata::UserData;

/// A weight, doubled.
#[derive(Debug)]
pub struct Heft(pub u32);

/// What listening asks of the user data.
pub trait ListeningData {
    /// The name's length and the count: listening's.
    fn weight(&self) -> u32;

    /// The weight, doubled: listening's.
    fn doubled(&self) -> Heft;
}

impl ListeningData for UserData {
    fn weight(&self) -> u32 {
        self.name.len() as u32 + self.count()
    }

    fn doubled(&self) -> Heft {
        Heft(self.weight() * 2)
    }
}
