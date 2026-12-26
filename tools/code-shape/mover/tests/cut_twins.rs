//! A cut file's function whose twin (the same name under another cfg) the index's build left out: the twin holds no
//! unit, and goes where its twin goes.

mod common;

#[test]
fn a_cut_files_item_the_index_left_out_goes_with_its_twin() {
    common::moves_as_expected("cut_twins");
}
