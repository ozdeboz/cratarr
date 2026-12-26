//! A method the lifts table lists (docs/versions/0.20.md, "The mover": the lifts): its impl's piece in the crate the plan
//! places it in becomes a free function there, its receiver a parameter named as its type, and its call sites call
//! that function as the lifts' call sites say, a reference passed as it is.

mod common;

#[test]
fn a_lifted_method_becomes_a_free_function_and_its_callers_call_it() {
    common::moves_as_expected("lift_method");
}
