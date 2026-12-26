//! A re-export of what the plan deletes (`-`; docs/versions/0.20.md, "The mover": the deletions): a re-export of an
//! item of a file deleted whole goes, with its line; a leaf naming a deleted item leaves its braces, and the use keeps
//! the rest.

mod common;

#[test]
fn a_re_export_of_what_the_plan_deletes_goes_with_it() {
    common::moves_as_expected("delete_reexported");
}
