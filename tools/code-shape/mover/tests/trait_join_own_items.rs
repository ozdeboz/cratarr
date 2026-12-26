//! One trait's pieces from two files joining in its file (docs/versions/0.20.md, "The mover": the traits): a
//! joined piece's use of what the trait's file holds, the trait or an item sent with it, goes; the file binds
//! the name itself.

mod common;

#[test]
fn a_joined_pieces_use_of_its_trait_files_own_items_goes() {
    common::moves_as_expected("trait_join_own_items");
}
