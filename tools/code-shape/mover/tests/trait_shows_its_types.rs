//! A type a trait's method returns, sent with the trait (docs/versions/0.20.md, "The mover": the traits): the
//! trait is public, so what its methods show is made public too, as a needed function's types are.

mod common;

#[test]
fn a_traits_methods_show_their_types() {
    common::moves_as_expected("trait_shows_its_types");
}
