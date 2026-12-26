//! Crate b.

pub mod hub;
/// Five, of a's hub of five.
pub fn five() -> u32 {
    fix_a::hub::ruled(&fix_a::hub::Hub(5), &fix_a::rules::Rule(1))
}
