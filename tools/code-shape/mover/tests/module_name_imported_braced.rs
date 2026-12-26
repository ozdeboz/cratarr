//! A module cut in two whose pieces both leave its crate, one arriving in a module that imports it by its name
//! inside braces (`use fix_b::{parts::sync, two};` beside a `pub mod sync;` arriving; docs/versions/0.20.md, "The
//! mover": the modules): the braces leave that leaf, the rest staying, and each path that read through it is written
//! in full to where its item went (`fix_c::parts::sync::SyncService`), never left to read the arriving module.

mod common;

#[test]
fn a_braced_import_a_split_modules_piece_takes_the_name_of_leaves_and_its_paths_are_written_in_full() {
    common::moves_as_expected("module_name_imported_braced");
}
