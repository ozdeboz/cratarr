//! A module declared beside a use binding a function of its name, in a file the move writes (docs/versions/0.20.md,
//! "The mover"): the two are of two namespaces and do not clash, so the move applies.

mod common;

#[test]
fn a_module_beside_a_use_of_a_same_named_function_is_no_clash() {
    common::moves_as_expected("module_beside_same_named_fn");
}
