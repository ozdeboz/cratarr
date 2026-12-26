//! What stays: it names d, and d's helper in its tests.
pub fn kept() -> u32 {
    fix_d::base()
}

#[cfg(test)]
mod tests {
    #[test]
    fn kept_and_helped() {
        assert_eq!(super::kept() + fix_d::helper(), 3);
    }
}
