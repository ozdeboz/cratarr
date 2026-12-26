//! A moving test in a tests' module whose last use it does not need, a staying test below that use: the use its piece
//! takes there (a sibling's) is written after the last use it holds, not inside what it leaves out.

mod common;

#[test]
fn a_use_taken_in_a_tests_module_goes_after_the_last_use_held() {
    common::moves_as_expected("trait_test_after_uses");
}
