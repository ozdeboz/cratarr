//! A cut file's piece naming a sibling by its bare name, the sibling in another piece after the cut: the piece takes a
//! use of it where it lands, and the module it lands in is made public for that use.

mod common;

#[test]
fn a_piece_naming_a_sibling_cut_away_takes_a_use_of_it() {
    common::moves_as_expected("cut_bare");
}
