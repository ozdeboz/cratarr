//! Tests moving beside their trait's file read by `super` what moved into that file (docs/versions/0.20.md,
//! "The mover": the traits): a use, a fn body's path and a macro's tokens read it in the trait's file, not in
//! their source module.

mod common;

#[test]
fn a_moving_tests_super_path_reads_what_moved_into_the_trait_file() {
    common::moves_as_expected("trait_test_super_moved");
}
