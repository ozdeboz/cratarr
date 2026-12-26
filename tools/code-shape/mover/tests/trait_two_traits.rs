//! One file's methods moved into two traits of one crate (docs/versions/0.20.md, "The mover": the traits): the piece
//! going there parts by its impls, each trait's methods to its own file, a type's lifetime carried into its impl's
//! header, and a call from one trait's file to the other's method imports that trait.

mod common;

#[test]
fn one_files_methods_go_to_two_traits_each_in_its_file() {
    common::moves_as_expected("trait_two_traits");
}
