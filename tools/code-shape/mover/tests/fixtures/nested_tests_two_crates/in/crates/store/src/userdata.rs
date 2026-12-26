//! The user data.

/// The user data: a count and a name.
pub struct UserData {
    pub count: u32,
    pub name: String,
}

impl UserData {
    /// User data of a count, unnamed.
    pub fn new(count: u32) -> Self {
        Self { count, name: String::new() }
    }

    /// The count: listening's.
    pub fn weight(&self) -> u32 {
        self.count
    }

    /// Whether it is left out, unnamed: crates'.
    pub fn excluded(&self) -> bool {
        self.name.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod se1 {
        use super::*;

        /// One weighs one.
        #[test]
        fn weighs() {
            assert_eq!(UserData::new(1).weight(), 1);
        }

        /// An unnamed one is left out.
        #[test]
        fn excludes() {
            assert!(UserData::new(1).excluded());
        }
    }
}
