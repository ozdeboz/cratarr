//! A cut file's module under a cfg the index's build left out (a platform's own code, read by no index): it holds no
//! unit and has no twin, and stays with the file's home, the piece its declaration's crate keeps.

mod common;

#[test]
fn a_cut_files_module_the_index_left_out_stays_with_its_home() {
    common::moves_as_expected("cut_cfg_module");
}
