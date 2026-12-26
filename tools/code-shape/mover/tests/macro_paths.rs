//! Paths written in a macro's tokens (`format!`, `vec!`, `assert_eq!`) change as written paths do: the index resolves
//! their tokens, as it does a path's.

mod common;

#[test]
fn paths_in_a_macros_tokens_change_as_written_ones() {
    common::moves_as_expected("macro_paths");
}
