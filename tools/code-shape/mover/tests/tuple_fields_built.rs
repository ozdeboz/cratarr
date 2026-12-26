//! A body moved up building a tuple struct that stays below, its field visible crate-wide: building it there needs the
//! field `pub`, as the struct is.

mod common;

#[test]
fn a_tuple_struct_built_from_above_gets_its_fields_widened() {
    common::moves_as_expected("tuple_fields_built");
}
