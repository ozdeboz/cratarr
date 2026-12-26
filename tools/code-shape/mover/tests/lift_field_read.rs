//! A lifted method reading its type's fields (docs/versions/0.20.md, "The mover": the lifts; the hub keeps its fields,
//! the owner's ruling): a private field is read through an accessor the type gains, `pub fn f(&self) -> &T`, listed
//! for the ratchet; a public one is read as it is.

mod common;

#[test]
fn a_lifted_method_reads_a_private_field_through_an_accessor() {
    common::moves_as_expected("lift_field_read");
}
