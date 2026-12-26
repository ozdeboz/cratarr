//! What goes to b: it names p, q and an outside crate.

/// Their sum.
pub fn go() -> u32 {
    fix_p::value() + fix_q::value() + odd::value()
}
