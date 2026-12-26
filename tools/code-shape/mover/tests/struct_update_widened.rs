//! A fn moving to another crate that builds a struct of its home by a functional update (docs/versions/0.20.md,
//! "The mover": visibility): the update reads every field, those it does not name too, so a crate-private one is
//! widened as a named one is.

mod common;

#[test]
fn a_struct_update_from_another_crate_widens_every_field() {
    common::moves_as_expected("struct_update_widened");
}
