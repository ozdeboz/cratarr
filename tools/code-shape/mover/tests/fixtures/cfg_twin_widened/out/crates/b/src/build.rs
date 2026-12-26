//! The build.

/// What a journal reads.
pub fn read(j: &fix_a::folders::Journal) -> u32 {
    j.reader()
}
