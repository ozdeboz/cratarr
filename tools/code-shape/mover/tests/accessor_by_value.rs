//! A hub's field of a type copied by value (a number, a bool, a char) read through the accessor the move makes: the
//! accessor returns it by value, so every read taking the value compiles as before (`self.count.min(9)`: on `&u32`,
//! `min` would be `Ord::min` of two references, the census's kind of E0308).

mod common;

#[test]
fn a_copied_fields_accessor_returns_it_by_value() {
    common::moves_as_expected("accessor_by_value");
}
