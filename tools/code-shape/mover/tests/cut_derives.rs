//! A cut file's type that an outside crate derives stays where it is: its derive names that crate for the piece that
//! holds it alone, so the crate the other piece goes to lists nothing for it.

mod common;

#[test]
fn a_cut_files_derive_names_its_crate_for_the_piece_that_holds_it_alone() {
    common::moves_as_expected("cut_derives");
}
