//! The user data.

/// The user data: a count and a name.
pub struct UserData {
    count: u32,
    pub name: String,
}

impl UserData {
    /// Its `count`, read by a handle's method (an accessor the move made).
    pub fn count(&self) -> u32 {
        self.count
    }
}

impl UserData {
    /// User data of a count, unnamed.
    pub fn new(count: u32) -> Self {
        Self { count, name: String::new() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new user data is unnamed.
    #[test]
    fn unnamed() {
        assert_eq!(UserData::new(3).name.len(), 0);
    }
}
