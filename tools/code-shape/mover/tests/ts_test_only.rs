//! A type whose writer (ts-rs's derive) its crate's tests alone derive (`cfg_attr(test, ..)`) goes down to another
//! crate, read as a field by a page's type of the crate it leaves (census 3: AutoplayMode to domain, read by base's
//! playon_base.rs): that crate's tests build it without `test`, so its derive is opened to the test helpers' feature,
//! which those tests turn on.

mod common;

#[test]
fn a_test_only_writer_read_from_another_crate_is_opened_to_the_test_helpers_feature() {
    common::moves_as_expected("ts_test_only");
}
