//! A tuple struct's field read (`.0`), not built, by code moving to another crate: the struct's fields are widened with
//! it, as no occurrence names a tuple field.

mod common;

#[test]
fn a_tuple_structs_fields_read_from_above_are_widened() {
    common::moves_as_expected("tuple_field_read");
}
