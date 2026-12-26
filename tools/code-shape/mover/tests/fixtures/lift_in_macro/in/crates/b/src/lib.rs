//! Crate b.

/// The hub's total, checked as it is read.
pub fn run(hub: &fix_a::hub::Hub) -> u32 {
    assert!(hub.total() > 0, "a total of {}", hub.total());
    hub.total()
}

/// A hub made here: its total.
pub fn made() -> bool {
    let hub = fix_a::hub::Hub(1);
    assert_eq!(hub.total(), 3, "{}", vec![hub.total()].len());
    matches!(hub.total(), n if n > 2) && matches!(3, n if n == hub.total())
}
