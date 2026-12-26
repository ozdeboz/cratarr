//! A test of an owner's methods, moved with them (docs/versions/0.20.md, "The mover": the traits; test-moves `move`):
//! it lands in `<trait file>_tests.rs` beside its trait's file, declared there under `cfg(test)` by that path, in a
//! module of its source module's name, with the helpers it alone calls. That module reads the trait's file
//! (`super::super::*`) where it read its source module, and imports what it names there from the hub's crate; the tests
//! that stay keep their place.

mod common;

#[test]
fn a_moving_test_lands_beside_its_traits_file() {
    common::moves_as_expected("trait_test_move");
}
