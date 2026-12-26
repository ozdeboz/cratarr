//! A piece of trait methods holding a testing module's helper too, inside an inline module whose units stay: the
//! modules' braces around it land in the trait's file as written.

mod common;

#[test]
fn a_piece_of_trait_methods_holds_a_testing_helper_in_its_modules() {
    common::moves_as_expected("trait_piece_testing");
}
