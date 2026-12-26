//! Crate b.

pub mod hub;
/// Five, of a's hub of five, as written.
pub fn five() -> String {
    fix_a::hub::written(&fix_a::hub::Hub(5))
}
