//! A whole file the plan deletes (`-`; docs/versions/0.20.md, "The mover": the deletions): it is gone, with its
//! module's declaration in the file declaring it and the files of the modules declared in it.

mod common;

#[test]
fn a_file_the_plan_deletes_goes_with_its_declaration_and_its_modules_files() {
    common::moves_as_expected("delete_file");
}
