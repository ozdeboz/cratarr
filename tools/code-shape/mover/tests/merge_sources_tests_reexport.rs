//! A testing module parted between its trait's crate and its own, re-exporting helpers of another module (census 6:
//! requests' track_intake.rs testing, `pub use crate::{app::track_intake_base::testing::…}`), its moving helper reading
//! one of them and its moving tests reading another through `use super::testing::*`: the piece landing in the trait's
//! tests keeps the re-export whole.

mod common;

#[test]
fn a_parted_testing_module_keeps_its_re_export_whole() {
    common::moves_as_expected("merge_sources_tests_reexport");
}
