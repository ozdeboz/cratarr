//! Listening's methods on the user data, as an extension trait the move made.
use fix_store::userdata::UserData;

/// How many a weight counts each letter of its name as.
const LETTER: u32 = 1;

/// A name's weight in letters.
fn letters(name: &str) -> u32 {
    name.len() as u32 * LETTER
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
        letters(&self.name) + self.count()
    }

    fn doubled(&self) -> u32 {
        self.weight() * 2
    }
}
