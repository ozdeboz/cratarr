//! A const in a moving test's body that the plan names (the index names it as one of the tests' module's items): it is
//! carried by the test holding it, no placement of its own, no refusal.

mod common;

#[test]
fn a_const_in_a_moving_tests_body_the_plan_names_goes_with_its_test() {
    common::moves_as_expected("test_local_const_rows");
}
