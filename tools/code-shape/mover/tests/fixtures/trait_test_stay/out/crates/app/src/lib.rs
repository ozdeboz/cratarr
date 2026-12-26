//! Crate app.

/// Listening's run.
pub fn both(ud: &fix_store::userdata::UserData) -> u32 {
    fix_listening::run(ud)
}

#[cfg(test)]
mod tests {
    use fix_store::userdata::UserData;
    use fix_listening::listening_data::ListeningData;

    /// The weight is the count, unnamed.
    #[test]
    fn weighs() {
        assert_eq!(UserData::new(1).weight(), 1);
    }
}
