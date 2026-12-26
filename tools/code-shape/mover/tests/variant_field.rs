//! A function reading an enum variant's field moves out of the enum's crate: the field is as visible as its enum, never
//! widened itself (rustc refuses a visibility on a variant's field); a public enum needs nothing.

mod common;

#[test]
fn a_variants_field_read_from_another_crate_is_not_widened() {
    common::moves_as_expected("variant_field");
}
