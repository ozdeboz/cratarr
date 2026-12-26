//! A file moving to a crate the move makes: the crate is made as the others are, its description from the rules
//! (`new-crates.tsv`), and the workspace lists it.

mod common;

#[test]
fn a_crate_the_plan_names_is_made() {
    common::moves_as_expected("new_crate");
}
