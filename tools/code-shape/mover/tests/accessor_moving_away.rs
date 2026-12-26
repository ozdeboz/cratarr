//! An accessor an earlier move made that moves away itself, into an owner's trait (docs/versions/0.20.md, "The
//! mover": the traits): the hub keeps no such accessor, so it gains one under the other name (`count_field`),
//! and every read of the field is written so.

mod common;

#[test]
fn an_accessor_moving_away_is_made_anew_on_its_hub() {
    common::moves_as_expected("accessor_moving_away");
}
