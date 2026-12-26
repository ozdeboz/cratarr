//! Crate b.

use fix_a::hub::Lack;

/// How many of the copies are copied.
pub fn copied(lacks: &[(u32, Lack)]) -> usize {
    lacks.iter().filter(|(_, l)| l.copies()).count()
}

/// Whether a copy lacking `lack` is copied.
pub fn one(lack: Lack) -> bool {
    lack.copies()
}

/// Whether the lacks named outright copy as they should.
pub fn known() -> bool {
    Lack::Nothing.copies() && !Lack::Short.copies()
}
