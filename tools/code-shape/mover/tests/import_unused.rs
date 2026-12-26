//! A move's imports left unused (docs/versions/0.20.md, "The mover": the move ends with no warnings): a caller reaching a
//! lifted method through its type's import calls the function by its path, and the import, used no more, is dropped as
//! the compiler says.

mod common;

#[test]
fn an_import_the_move_left_unused_is_dropped() {
    common::moves_as_expected("import_unused");
}
