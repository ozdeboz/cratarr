//! A testing helper with no row of its own, reached from rows sending helpers to two crates: it goes to the lower,
//! where the helper staying there that calls it reaches it, not with the tests above.

mod common;

#[test]
fn a_testing_helper_reached_from_rows_to_two_crates_goes_to_the_lower() {
    common::moves_as_expected("testing_helper_below_rows");
}
