//! A field named in a macro's tokens (`matches!(x, Who { admin: true, .. })`) where its type moves away
//! (docs/versions/0.20.md, "The mover": the cuts): the index reads it as the field, no item of a module, so
//! nothing imports it; the type's name is imported as any sibling's.

mod common;

#[test]
fn a_field_in_a_macros_tokens_is_no_item_to_import() {
    common::moves_as_expected("field_in_macro");
}
