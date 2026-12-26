//! Two crates' parts of one module moving into a third crate (census 1: incoming's and media's `analysis`, in analyses):
//! the stub joins the full one, and the crate they land in declares the module once. A bare declaration (no comment, no
//! attribute) adds nothing, whichever crate's comes first; two that each carry lines of their own and differ are not the
//! mover's to choose between.

mod common;

#[test]
fn a_module_two_crates_move_in_is_declared_once() {
    common::moves_as_expected("merge_module_decl");
}

#[test]
fn two_declarations_carrying_different_lines_are_refused() {
    common::refuses(
        "merge_module_decl_refused",
        concat!(
            "crates/c/src/lib.rs: analysis declared twice, by crates/a/src/lib.rs and crates/b/src/lib.rs, ",
            "each with lines of its own",
        ),
    );
}
