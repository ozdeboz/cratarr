//! Crate b.

pub mod hub;
/// The hub's total, checked as it is read.
pub fn run(hub: &fix_a::hub::Hub) -> u32 {
    assert!(crate::hub::total(hub) > 0, "a total of {}", crate::hub::total(hub));
    crate::hub::total(hub)
}

/// A hub made here: its total.
pub fn made() -> bool {
    let hub = fix_a::hub::Hub(1);
    assert_eq!(crate::hub::total(&hub), 3, "{}", vec![crate::hub::total(&hub)].len());
    matches!(crate::hub::total(&hub), n if n > 2) && matches!(3, n if n == crate::hub::total(&hub))
}
