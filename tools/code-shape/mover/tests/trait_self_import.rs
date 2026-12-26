//! A trait's file reads its own trait (docs/versions/0.20.md, "The mover": the traits): a free function moving into
//! the trait's file calls the trait's methods there without importing it; the file never imports its own trait.

mod common;

#[test]
fn a_trait_file_never_imports_its_own_trait() {
    common::moves_as_expected("trait_self_import");
}
