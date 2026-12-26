//! Listening's methods on the user data, as an extension trait the move made.
pub(crate) mod served;
use fix_store::userdata::UserData;

/// What listening asks of the user data.
pub trait ListeningData {
    /// The name's length, held: listening's.
    fn weight(&self) -> usize;

    /// The name, held: listening's.
    fn held(&self) -> String;
}

impl ListeningData for UserData {
    fn weight(&self) -> usize {
        self.name.len() + served::HELD.len()
    }

    fn held(&self) -> String {
        self.name.clone() + served::HELD
    }
}
