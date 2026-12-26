//! A free fn moving away that reads a hub's private field inside a macro's call (`vec![ud.count + 1]`; the census's
//! `tokio::select!` arm, 2026-12-22): the read becomes the accessor's call as any other does. A macro's arguments are
//! tokens, not expressions, to the syntax tree: the read is told by its tokens, `.` before the field and no `(` after.

mod common;

#[test]
fn a_field_read_inside_a_macro_call_reads_its_accessor() {
    common::moves_as_expected("field_read_in_macro");
}
