//! A file of another crate reading a cut module by a glob (`use fix_a::hub::*;`) and an item of its inline testing
//! module, parted between pieces, by a use of its own (census 4's incoming_catalogue_tests.rs): the glob brings the
//! module's own items alone, so the testing module's piece is no piece it reads, and no glob of it is written (one
//! would lead its `testing::` paths to the wrong part, or, as in the census, to a place that is not there).

mod common;

#[test]
fn a_glob_of_a_cut_module_takes_no_piece_for_its_testing_modules_items_used_apart() {
    common::moves_as_expected("glob_nested_explicit");
    let summary = common::summary("glob_nested_explicit");
    let written: Vec<&String> =
        summary.imports.iter().filter(|l| l.contains("crates/b/src/lib.rs") && l.contains("crate::hub::*")).collect();
    assert!(written.is_empty(), "no glob of b's piece to drop: {written:?}");
}
