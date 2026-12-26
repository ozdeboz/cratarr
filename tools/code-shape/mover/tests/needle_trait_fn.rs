//! A test's string naming a public method the move makes a trait's (`pub fn <name>(`, a needle a test finds in the
//! source): a trait's method has no `pub`, so the string names it without; one naming a method that stays public stays.

mod common;

#[test]
fn a_needle_naming_a_method_made_a_traits_drops_its_pub() {
    common::moves_as_expected("needle_trait_fn");
}
