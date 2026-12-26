//! Crate b.

pub mod hub;
/// Five, past a's meter at nothing.
pub fn five() -> u32 {
    fix_a::meter::Meter::open().read() + 5
}
