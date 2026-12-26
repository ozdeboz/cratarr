//! A lifted method taking `&self` (docs/versions/0.20.md, "The mover": the lifts), called on a local that shadows a
//! reference parameter of its name (`let lack = *lack;`): the local is a value by the type the index gives it, so the
//! call lends it, `copies(&lack)`, as one on any value does.

mod common;

#[test]
fn a_ref_receiver_shadowing_a_reference_parameter_is_lent() {
    common::moves_as_expected("lift_ref_shadowed");
}
