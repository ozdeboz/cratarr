//! Crate requests.

/// The count after `n`.
pub fn after(n: u32) -> u32 {
    fix_store::count::next(n)
}
