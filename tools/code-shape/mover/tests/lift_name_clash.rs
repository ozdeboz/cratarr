//! Two types' methods of one name lifted into one file (docs/versions/0.20.md, "The mover": the lifts): their free
//! functions would share the name, so each is named by its type (`ended_as_str`, `kind_as_str`), never numbered nor
//! merged, and its call sites call it by that name.

mod common;

#[test]
fn lifted_methods_sharing_a_name_in_one_file_are_named_by_their_types() {
    common::moves_as_expected("lift_name_clash");
}
