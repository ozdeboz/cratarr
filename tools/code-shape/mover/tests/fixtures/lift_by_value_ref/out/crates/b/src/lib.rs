//! Crate b.

pub mod hub;
use fix_a::hub::Lack;

/// How many of the copies are copied.
pub fn copied(lacks: &[(u32, Lack)]) -> usize {
    lacks.iter().filter(|(_, l)| crate::hub::copies(*l)).count()
}

/// Whether a copy lacking `lack` is copied.
pub fn one(lack: Lack) -> bool {
    crate::hub::copies(lack)
}
