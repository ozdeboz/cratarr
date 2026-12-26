//! A test going up from a file whose units all stay, the plan naming none of them: the file is cut as any other, its
//! production code staying whole, never a helper following the tests; the test reads it by uses of its paths, a private
//! method widened.

mod common;

#[test]
fn a_test_going_up_reaches_production_code_that_stays_by_path() {
    common::moves_as_expected("tests_reach_production");
}
