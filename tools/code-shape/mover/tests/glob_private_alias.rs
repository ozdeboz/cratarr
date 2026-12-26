//! A tests' file reading through `use super::*` a name its parent module imports privately, an alias a re-export gives
//! the item (`pub use crate::rules::Rule as Weight;`), the module cut and the file's moving tests going to another crate
//! (census 3: library_wm_tests.rs's `Kind`, copies.rs's `LibraryKind as Kind`): imported by the name it reads.

mod common;

#[test]
fn a_private_uses_alias_is_imported_by_that_name_where_a_glob_read_it() {
    common::moves_as_expected("glob_private_alias");
}
