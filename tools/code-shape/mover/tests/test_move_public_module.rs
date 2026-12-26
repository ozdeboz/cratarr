//! A test the test-moves table moves, in a tests' module the cut does not split (a public one: other files may name its
//! items), its other tests staying: refused by the test's name, never left home unsaid.

mod common;

#[test]
fn a_moving_test_in_a_module_that_does_not_split_is_refused() {
    common::refuses_only(
        "test_move_public_module",
        "crates/a/src/hub.rs: line 32: test totals goes to b, in a tests' module that does not split (it has a visibility: other files may name its items); not built yet",
    );
}
