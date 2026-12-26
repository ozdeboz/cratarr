//! Another crate names after the move a module and a function whose bodies read definitions of their file only in code
//! under `#[cfg(test)]` (census 13c: core's `run::cost`, its tests module's `spin`; accounts' `Sessions::open`, setting
//! its test-only field): those reads are the tests', so nothing is opened, and no feature build is left a use or a
//! definition nothing reads.

mod common;

#[test]
fn reads_under_cfg_test_in_a_named_items_body_open_nothing() {
    common::moves_as_expected("open_gates_test_reads");
}
