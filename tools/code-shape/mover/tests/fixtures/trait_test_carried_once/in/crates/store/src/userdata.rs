//! The user data.

use std::collections::BTreeSet;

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
        self.weight() * 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// User data of one.
    fn one() -> UserData {
        UserData::new(1)
    }

    /// One's weight, doubled.
    #[test]
    fn doubles() {
        let doubled: BTreeSet<u32> = BTreeSet::from([one().doubled()]);
        assert!(doubled.contains(&2));
    }

    /// A new user data is unnamed.
    #[test]
    fn unnamed() {
        assert_eq!(UserData::new(3).name.len(), 0);
    }
}
