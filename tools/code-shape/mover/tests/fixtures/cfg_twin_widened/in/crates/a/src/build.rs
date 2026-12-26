//! The build.

/// What a journal reads.
pub fn read(j: &crate::folders::Journal) -> u32 {
    j.reader()
}
