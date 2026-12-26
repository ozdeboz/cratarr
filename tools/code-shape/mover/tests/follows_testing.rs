//! Helpers of a testing module follow their users up (the support table's follows rows, as plan and lift rows): one as
//! it is, a fixture's associated fn and method as free fns, into the same testing module of the crate above; the use
//! only what went read goes, the helper staying keeps its own.

mod common;

#[test]
fn a_testing_modules_helpers_follow_their_users_as_they_are_and_lifted() {
    common::moves_as_expected("follows_testing");
}
