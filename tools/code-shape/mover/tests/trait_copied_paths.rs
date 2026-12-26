//! Text the move copies from a file, a trait's declaration of a method (its signature) and an accessor's type
//! (its field's), is that text as the move writes it (docs/versions/0.20.md, "The mover": the traits): a path
//! there changes as it does where it was copied from.

mod common;

#[test]
fn copied_signatures_and_field_types_take_their_paths_changes() {
    common::moves_as_expected("trait_copied_paths");
}
