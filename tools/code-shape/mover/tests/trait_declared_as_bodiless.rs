//! A trait's declaration of a method is a function without a body (docs/versions/0.20.md, "The mover": the
//! traits): it carries the method's own `cfg`, as its impl does, and its parameters by name alone (`mut more`
//! declared as `more`): a pattern is no parameter a bodiless function takes.

mod common;

#[test]
fn a_declaration_takes_its_methods_cfg_and_its_parameters_names() {
    common::moves_as_expected("trait_declared_as_bodiless");
}
