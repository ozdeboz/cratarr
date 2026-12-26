//! A free fn moving away (docs/versions/0.20.md, "The mover": the accessors) that reads a hub's private field which a
//! moved method reads through the accessor the move makes: it reads the accessor too, `ud.count()`, through any
//! receiver (here an `Arc`), and the field stays private.

mod common;

#[test]
fn a_moved_fn_reads_a_private_field_through_its_accessor() {
    common::moves_as_expected("field_read_by_moved_fn");
}
