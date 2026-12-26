//! What reads the copies, moving to i with them.
use super::copies::{Copy, Kind};

/// Whether a copy is the main library's.
pub fn main(c: &Copy) -> bool {
    c.kind == Kind::Main
}

/// A copy in the main library.
pub fn a_main() -> Copy {
    Copy { kind: super::copies::Kind::Main }
}
