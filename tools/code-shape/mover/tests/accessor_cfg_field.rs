//! An accessor of a field under a `cfg` (docs/versions/0.20.md, "The mover": the traits): it carries the field's
//! `cfg`, as the field is not there where it is off.

mod common;

#[test]
fn an_accessor_carries_its_fields_cfg() {
    common::moves_as_expected("accessor_cfg_field");
}
