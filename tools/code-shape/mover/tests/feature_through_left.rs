//! A feature a crate's code needs, on until the move through another crate's line (b's tests and its test helpers' feature
//! turned l's on, whose entry turns a's on), when the move takes that crate's last reader away with its line: the need
//! was there before and is there after, but nothing meets it any more (the landing gate, 2026-12-24: records' tests over
//! base's `Kind`, on through listening; built alone they failed, built with the rest another crate had it on). Its own
//! lines meet it: the tests' by a dev line, the test helpers' by its feature's entry.

mod common;

#[test]
fn a_feature_needed_and_turned_on_through_a_crate_that_left_is_turned_on_by_the_crate_itself() {
    common::moves_as_expected("feature_through_left");
}
