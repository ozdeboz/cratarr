//! A method moved into its trait reading its type's private field through another receiver than `self` (a
//! local holding the hub; docs/versions/0.20.md, "The mover": the traits): the read goes through the field's
//! accessor, as one on `self` does; the index says which type's field the name reads.

mod common;

#[test]
fn a_private_field_read_through_a_local_reads_its_accessor() {
    common::moves_as_expected("trait_field_through_local");
}
