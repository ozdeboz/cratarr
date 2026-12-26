//! A cut file whose declaring file moves whole: the piece going with it stays declared there, and the piece staying
//! is declared in a parent its crate makes.

mod common;

#[test]
fn a_cut_files_pieces_are_declared_where_each_goes_when_its_declarer_moves() {
    common::moves_as_expected("cut_declarer");
}
