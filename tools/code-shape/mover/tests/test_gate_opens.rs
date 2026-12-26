//! A test going up reading what its crate's tests alone compile (`#[cfg(test)]`: an item's own, an inline module's, a
//! file's declaration's): each such gate opens to the test helpers' feature, as a crate's tests compile the libraries
//! below without `test`; the crate above turns that feature on for its tests, and what the opened code names of a
//! crate the tests alone depended on becomes the feature's.

mod common;

#[test]
fn a_test_gone_up_opens_the_tests_gates_it_reads() {
    common::moves_as_expected("test_gate_opens");
}
