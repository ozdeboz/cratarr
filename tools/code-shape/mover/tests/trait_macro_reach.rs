//! A `macro_rules!` whose callers move where its textual scope does not reach (docs/versions/0.20.md, "The
//! mover": the cuts): it is exported by path after its definition (`pub(crate) use`), and each such caller's
//! file imports it.

mod common;

#[test]
fn a_macros_caller_beyond_its_textual_scope_imports_it_by_path() {
    common::moves_as_expected("trait_macro_reach");
}
