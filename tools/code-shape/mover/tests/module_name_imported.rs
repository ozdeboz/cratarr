//! A module the move declares in a file importing a module of that name from below (`use fix_b::sync;` beside
//! a `pub mod sync;` arriving; docs/versions/0.20.md, "The mover": the modules): the import leaves its use, and
//! each path that read through it is written in full; no re-export joins the two.

mod common;

#[test]
fn an_import_a_declared_module_takes_the_name_of_is_written_in_full() {
    common::moves_as_expected("module_name_imported");
}
