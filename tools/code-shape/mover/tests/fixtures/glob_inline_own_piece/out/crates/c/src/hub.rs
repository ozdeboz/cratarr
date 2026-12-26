//! The hub.
use fix_a::hub::Hub;

/// The hub's count, doubled: going to c.
pub fn doubled(hub: &Hub) -> u32 {
    hub.0 * 2
}

#[cfg(test)]
mod tests {
    use super::*;
    use fix_b::hub::testing::one;

    /// One, doubled: going to c.
    #[test]
    fn one_doubled() {
        assert_eq!(doubled(&one()), 2);
    }
}
