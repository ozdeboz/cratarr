//! A tests module of a file of its own (`#[path]`) whose tests follow their methods into a trait's file is declared
//! in that file (docs/versions/0.20.md, "The mover": the traits): no module of the source's name is made for it
//! alone, to clash with a use the move writes.

mod common;

#[test]
fn a_path_tests_module_is_declared_in_its_traits_file() {
    common::moves_as_expected("path_tests_follow_trait");
}
