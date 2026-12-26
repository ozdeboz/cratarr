//! The tests of what the plan deletes (`-`; docs/versions/0.20.md, "The mover": the deletions): a test naming a
//! deleted item goes with it, whatever else it names, since it cannot compile without it; the module keeps the rest.

mod common;

#[test]
fn a_test_naming_a_deleted_item_goes_with_it() {
    common::moves_as_expected("delete_tested");
}
