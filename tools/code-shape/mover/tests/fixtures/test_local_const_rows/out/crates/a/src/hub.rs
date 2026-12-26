//! The hub.

/// The hub: a count.
pub struct Hub(pub u32);

/// The count, tripled: staying.
pub fn tripled(hub: &Hub) -> u32 {
    hub.0 * 3
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hub of two, for the tripling test: staying.
    fn two() -> Hub {
        Hub(2)
    }

    /// Two tripled is six.
    #[test]
    fn triples() {
        assert_eq!(tripled(&two()), 6);
    }
}
