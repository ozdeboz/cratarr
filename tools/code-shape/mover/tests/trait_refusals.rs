//! A dry run's refusals all at once (docs/versions/0.20.md, "The mover": the traits): the trait-uses table's rows are
//! each judged, and the move refused with every row's refusal, not the first alone; nothing is written.

mod common;

#[test]
fn every_refused_call_site_is_named_at_once() {
    common::refuses("trait_refusals", "crates/listening/src/lib.rs\t40");
    common::refuses("trait_refusals", "crates/app/src/lib.rs\t41");
}
