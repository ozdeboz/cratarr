//! A field read from the crate a file moves to is widened, and so is the private type it holds: a value of a private
//! type used in another crate fails the compiler ("type … is private"), as the census's MbRelation's `url` (MbUrl) did.

mod common;

#[test]
fn the_type_a_widened_field_holds_is_widened_with_it() {
    common::moves_as_expected("field_type_widened");
}
