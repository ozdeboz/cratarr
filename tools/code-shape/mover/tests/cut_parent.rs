//! A module whose parent is a cut file's module, going to a crate one of the cut file's pieces goes to, is declared in
//! that piece.

mod common;

#[test]
fn a_module_moving_under_a_cut_files_piece_is_declared_in_it() {
    common::moves_as_expected("cut_parent");
}
