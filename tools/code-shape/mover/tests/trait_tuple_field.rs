//! A method moved into its trait reading its type's private tuple field (`self.0`): refused by name, as the accessor
//! step reads named fields alone and the field would be read from another crate (docs/versions/0.20.md, "The mover":
//! the traits).

mod common;

#[test]
fn a_moved_method_reading_a_private_tuple_field_is_refused() {
    common::refuses(
        "trait_tuple_field",
        "crates/store/src/journal.rs: line 14: Rows::length, moved into its trait, reads its type's private tuple field 0; an accessor for it is not built yet",
    );
}
