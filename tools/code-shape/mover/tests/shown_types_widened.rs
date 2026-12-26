//! A struct named from the crate a file moves to shows a public field whose type alias, and that alias's parameter, are
//! private: they are widened with it, as one more private than what shows it fails the compiler's private_interfaces.

mod common;

#[test]
fn the_types_a_widened_struct_shows_are_widened_with_it() {
    common::moves_as_expected("shown_types_widened");
}
