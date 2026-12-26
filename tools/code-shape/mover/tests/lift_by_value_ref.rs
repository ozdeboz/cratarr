//! A lifted method taking its receiver by value (docs/versions/0.20.md, "The mover": the lifts), called on a
//! reference the method call read through (a closure pattern's binding of a `Copy` type): the call reads the value,
//! `*l`, by the receiver's type the index gives; one called on a value passes it as it is.

mod common;

#[test]
fn a_by_value_receiver_called_on_a_reference_is_read_through_it() {
    common::moves_as_expected("lift_by_value_ref");
}
