//! A tests' file reading through `use super::*` names its parent module imports privately from an outside crate (a
//! function and a macro, `use std::{cmp::max, matches};`), the module cut and the file's moving tests going to another
//! crate (census 3: join_backing_tests.rs's `params!`, credits.rs's `use rusqlite::{.., params}`): imported as written.

mod common;

#[test]
fn a_private_use_of_an_outside_crates_items_is_imported_where_a_glob_read_them() {
    common::moves_as_expected("glob_private_extern");
}
