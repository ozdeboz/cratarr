//! A file moved up, its item still read below by a use: the cycle is refused by each naming of the item and by each
//! path's head naming the crate above, the line that makes the crate below depend on it.

mod common;

#[test]
fn a_cycle_says_the_heads_naming_the_crate_above() {
    common::refuses("cycle_heads", "crates/a/src/util.rs: line 3: names b after the move, a crate depending on a; that cycle is refused");
}
