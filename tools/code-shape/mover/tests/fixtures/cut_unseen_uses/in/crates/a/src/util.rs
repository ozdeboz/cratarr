//! a's utilities.
use crate::ext::Or;
use crate::names::READ;
use crate::names::TWO;

mod inner;

/// One, kept in a: its trait's method, called on a value.
pub fn keep() -> u32 {
    None.or_one()
}

/// A read's name, kept in a: named in a format string alone.
pub fn read() -> String {
    format!("{READ}!")
}

/// Two, kept in a: the module inside reads it through this file's use.
pub fn two() -> u32 {
    inner::two()
}

/// Three, going to b.
pub fn go() -> u32 {
    3
}
