//! What stays: its tests alone name p.
pub fn kept() -> u32 {
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn kept_is_below_p() {
        assert!(super::kept() < fix_p::value());
    }
}
