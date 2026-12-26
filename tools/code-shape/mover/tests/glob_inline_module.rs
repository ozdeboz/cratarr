//! A tests' file reading a cut module's inline testing module by a glob (`use super::testing::*`) beside a glob of the
//! module (census 3: library_ja_tests.rs, library_mtc_tests.rs, library_wm_tests.rs): the testing glob is no glob of the
//! module's pieces; it reads the testing module where its items went.

mod common;

#[test]
fn a_glob_of_a_cut_modules_inline_testing_reads_that_module() {
    common::moves_as_expected("glob_inline_module");
}
