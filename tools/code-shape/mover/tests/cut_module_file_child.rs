//! A module of its own file (`pub mod busy;`, hub/busy.rs) read by its bare name (`busy::two()`) through a tests'
//! module's `use super::*` by a test going to another crate (census 6: app's undo tests reading `out::Out` of
//! crates.rs): the module is imported where the test lands, from where its parent stays, as an inline one is.

mod common;

#[test]
fn a_file_module_read_by_its_bare_name_is_imported_with_its_reader() {
    common::moves_as_expected("cut_module_file_child");
}
