//! A feature's entry the move leaves naming a crate its crate's files no longer name (a forward, written for the
//! crates above) goes with that crate's line. What it turned on stays on in every build: where a build would lose it,
//! each crate turning on the forwarding feature turns on what it forwarded itself, in the same place.

mod common;

#[test]
fn a_forward_the_move_leaves_goes_and_what_it_turned_on_stays_on() {
    common::moves_as_expected("forwarded_feature");
}
