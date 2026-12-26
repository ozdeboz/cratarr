//! The user data.
pub mod words;

/// What a shout ends with.
const MARK: &str = "!";

/// A name's length, its spaces around it left out.
fn tidy(name: &str) -> u32 {
    name.trim().len() as u32
}

/// The user data: a count and a name.
pub struct UserData {
    count: u32,
    pub name: String,
}

impl UserData {
    /// User data of a count, unnamed.
    pub fn new(count: u32) -> Self {
        Self { count, name: String::new() }
    }

    /// The name's length and the count: listening's.
    pub fn weight(&self) -> u32 {
        Tally(tidy(&self.name) + self.count).total()
    }

    /// The weight, doubled: listening's.
    pub fn doubled(&self) -> u32 {
        self.weight() * 2
    }
}

/// A tally of a name's letters and a count.
struct Tally(u32);

impl Tally {
    /// The tally's total.
    fn total(&self) -> u32 {
        self.0
    }
}
