//! A module of its own file (`pub mod busy;`, hub/busy.rs) that is cut itself, its `factor` going with the fn reading
//! it by its bare name (`busy::factor()`) to another crate (census 11: app_data's `moved::follow_songs`, the piece of
//! `userdata::moved` landing beside the trait's file): read where its piece lands, as written, not imported from where
//! the module's home piece stays.

mod common;

#[test]
fn a_cut_file_modules_item_is_read_where_its_piece_lands() {
    common::moves_as_expected("cut_module_file_child_cut");
}
