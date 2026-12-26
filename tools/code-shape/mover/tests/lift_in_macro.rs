//! Lifts' calls inside a macro's arguments (docs/versions/0.20.md, "The mover": the lifts): rewritten as outside one,
//! the receiver borrowed as it is there, a macro inside the arguments read too.

mod common;

#[test]
fn a_lifted_methods_calls_inside_macros_follow_it() {
    common::moves_as_expected("lift_in_macro");
}
