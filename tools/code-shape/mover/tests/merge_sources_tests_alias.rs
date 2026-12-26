//! A testing module parted between its trait's crate and its own (census 3: requests' soulseek.rs `pub mod testing`), its
//! moving helper reading a name through a use that another use alone reads (`use crate::app::…::testing as bulk;`
//! then `use bulk::FakeAcoustid;`), the module opening with a comment and an inner attribute: the piece landing in
//! the trait's tests keeps both uses and the module's opening lines.

mod common;

#[test]
fn a_parted_testing_module_keeps_its_inner_attribute_and_a_use_another_use_reads() {
    common::moves_as_expected("merge_sources_tests_alias");
}
