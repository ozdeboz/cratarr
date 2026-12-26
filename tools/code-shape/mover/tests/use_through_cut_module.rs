//! A use through a cut file's module names the crate its leaf lands in: the module stands in each crate a piece of
//! its file lands in, so a use of the piece staying names no crate the others went to.

mod common;

#[test]
fn a_use_through_a_cut_module_names_the_crate_of_its_leaf() {
    common::moves_as_expected("use_through_cut_module");
}
