//! An item the plan deletes (`-`; docs/versions/0.20.md, "The mover": the deletions): its chunk leaves its file, the
//! docs before it with it, and so does what follows it there (an impl naming it); the file keeps the rest, less the uses
//! only the deleted code needed.

mod common;

#[test]
fn an_item_the_plan_deletes_goes_with_what_follows_it_and_the_uses_only_it_needed() {
    common::moves_as_expected("delete_item");
}
