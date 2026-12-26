//! A file the move makes from two sources, one holding a testing helper another crate's test reads (docs/
//! versions/0.20.md, "The mover": the traits): the helper goes to its source's stem, the stem's `mod` as
//! wide as that reader (`pub`), the test reading it there.

mod common;

#[test]
fn a_testing_helper_another_crate_reads_goes_to_its_stem_declared_as_wide() {
    common::moves_as_expected("merge_sources_testing");
}
