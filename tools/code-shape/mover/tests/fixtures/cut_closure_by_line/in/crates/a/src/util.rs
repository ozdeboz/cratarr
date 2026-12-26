//! a's utilities.

/// One, kept in a, its closure a plain one.
pub fn keep() -> u32 {
    let one = || 1;
    one()
}

/// Two, going to b, its closure the one the complexity list names.
pub fn go() -> u32 {
    let two = || 2;
    two()
}
