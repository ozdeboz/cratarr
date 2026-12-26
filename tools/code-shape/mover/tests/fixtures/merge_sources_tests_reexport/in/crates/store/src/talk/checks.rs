//! Talk' checks.

/// Whether talk is checked.
pub fn checked() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use crate::userdata::UserData;

    /// One's weight, doubled.
    #[test]
    fn talk_doubles() {
        assert_eq!(UserData::new(1).doubled(), 2);
    }
}
