//! A testing module opening with a comment and an inner attribute, calling a method the move puts in a trait: the
//! trait's `use` goes below the inner attribute, as Rust wants a module's inner attributes before its items.

mod common;

#[test]
fn a_use_goes_below_a_modules_inner_attributes() {
    common::moves_as_expected("inner_attrs_first");
}
