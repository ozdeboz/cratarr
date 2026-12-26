//! The user data.

/// A number, twice.
fn twice(x: u32) -> u32 {
    x * 2
}

/// The most a count weighs.
const LIMIT: u32 = 10;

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
        self.name.len() as u32 + self.count
    }

    /// The weight, doubled: listening's.
    pub fn doubled(&self) -> u32 {
        twice(self.weight()).min(LIMIT * 4)
    }
}

#[cfg(test)]
mod tests {
    use super::twice;
    use super::*;

    /// User data of one.
    fn one() -> UserData {
        UserData::new(1)
    }

    /// One's weight, doubled.
    #[test]
    fn doubles() {
        assert_eq!(one().doubled(), twice(1));
    }

    /// A count past the most weighs the most, doubled.
    #[test]
    fn most_doubled() {
        let most = super::LIMIT;
        assert!(UserData::new(99).doubled() <= twice(most), "under {}", super::LIMIT);
    }
}
