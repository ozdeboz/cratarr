//! A cut file's const read only as a pattern (`IN => ..`), staying while its reader moves (docs/versions/0.20.md,
//! "The mover": the cuts): the reader's piece imports it as any sibling it reads. Left out, the pattern would bind
//! anything, compiling with warnings alone.

mod common;

#[test]
fn a_const_read_as_a_pattern_is_carried_with_its_reader() {
    common::moves_as_expected("cut_pattern_const");
}
