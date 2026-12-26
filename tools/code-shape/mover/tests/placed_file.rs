//! A whole file whose own path in its new crate is taken goes to the place the rules give it (`places.tsv`): its
//! module is named by that place, and what imports it by its old name keeps that name.

mod common;

#[test]
fn a_file_goes_to_the_place_the_rules_give_it() {
    common::moves_as_expected("placed_file");
}
