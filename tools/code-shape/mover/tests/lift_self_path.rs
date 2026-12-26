//! A lifted method naming its type's functions through `Self` (docs/versions/0.20.md, "The mover": the lifts; Self as a
//! value or a return type stays refused, a method building its type staying with it): `Self::f` becomes the function's
//! path where f is lifted too, as the lifts' call sites say, and `Type::f` where f stays a method.

mod common;

#[test]
fn a_lifted_method_calls_through_self_by_the_function_or_the_type() {
    common::moves_as_expected("lift_self_path");
}
