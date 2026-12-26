//! An owner's methods moved into its extension trait with the free items of their file that the plan sends to the same
//! crate (docs/versions/0.20.md, "The mover": the traits): those land in the trait's file as written, above the trait,
//! their privacy kept, as only its impl there reads them.

mod common;

#[test]
fn a_traits_piece_takes_the_free_items_sent_with_it() {
    common::moves_as_expected("trait_free_items");
}
