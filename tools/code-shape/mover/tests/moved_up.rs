//! A unit moved up to a crate above its own, still named by code staying below: the crate below would depend on the
//! one above, which depends on it. Refused by each naming (among the heads naming the crate above), as the tables must
//! keep the unit down or move its callers.

mod common;

#[test]
fn a_unit_moved_up_still_named_below_is_refused() {
    common::refuses("moved_up", "crates/a/src/util.rs: line 5: names go, moved up to b, a crate depending on a; that cycle is refused");
}
