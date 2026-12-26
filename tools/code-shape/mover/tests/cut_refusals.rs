//! A dry run's refusals all at once (docs/versions/0.20.md, "The mover": the cuts): each cut file is judged, and the
//! move refused with every file's refusal, not the first alone; nothing is written.

mod common;

#[test]
fn every_refused_cut_is_named_at_once() {
    common::refuses("cut_refusals", "crates/a/src/one.rs: line 13");
    common::refuses("cut_refusals", "crates/a/src/two.rs: line 13");
}
