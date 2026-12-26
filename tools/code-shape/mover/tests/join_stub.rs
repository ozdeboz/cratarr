//! A split's leftover: a file moving onto its module's stub (a file of only its children's declarations and
//! re-exports) joins it, the stub's items going into the moving file and the stub's docs going with the split.

mod common;

#[test]
fn a_file_moving_onto_its_modules_stub_joins_it() {
    common::moves_as_expected("join_stub");
}
