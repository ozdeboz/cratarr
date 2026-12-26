//! A lifted method reading its type's fields in B1a, the move's first half (docs/versions/0.20.md, "The mover"): the
//! methods bound for handles stay where they are, and no hubs table is read; a lift still moves, and a private field it
//! reads is still read through the accessor its type gains.

mod common;

#[test]
fn in_b1a_a_lifted_method_still_reads_a_private_field_through_an_accessor() {
    common::moves_as_expected("lift_field_read_b1a");
}
