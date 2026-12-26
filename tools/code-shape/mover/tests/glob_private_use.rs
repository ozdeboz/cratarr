//! A tests' file reading through `use super::*` a name its parent module imports privately (`use crate::rules::Rule;`),
//! the module cut and the file's moving tests going with a piece to another crate (census 1's library_ja_tests.rs,
//! cause 34): a glob of a module elsewhere carries its public items alone, so the name is imported in the file itself.

mod common;

#[test]
fn a_name_a_cut_modules_private_use_binds_is_imported_where_a_glob_read_it() {
    common::moves_as_expected("glob_private_use");
}
