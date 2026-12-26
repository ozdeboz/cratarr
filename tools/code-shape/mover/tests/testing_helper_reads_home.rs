//! A testing module's helper the plan sends up, in a file whose units all stay: the file is cut as any other, what
//! stays staying whole; the helper reads what stays (`use super::*`) by uses of its paths, widened where private.

mod common;

#[test]
fn a_testing_helper_going_up_reads_what_stays_by_path() {
    common::moves_as_expected("testing_helper_reads_home");
}
