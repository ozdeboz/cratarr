//! A use binding a cut module's name leads to the piece the paths through it read, when they read none of the piece
//! its module's path names: the paths stay as written, the use is read, and its crate depends on that piece's alone.

mod common;

#[test]
fn a_use_of_a_cut_module_leads_to_the_piece_read_through_it() {
    common::moves_as_expected("cut_module_use");
}
