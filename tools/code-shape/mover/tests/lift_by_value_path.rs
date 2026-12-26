//! A lifted method taking its receiver by value (docs/versions/0.20.md, "The mover": the lifts), called on a
//! value named by a path (an enum's unit variant, a const): the value is passed as it is, `copies(Lack::Short)`;
//! a path's type the index gives as a reference is read through, as a local's is.

mod common;

#[test]
fn a_by_value_receiver_named_by_a_path_is_passed_as_it_is() {
    common::moves_as_expected("lift_by_value_path");
}
