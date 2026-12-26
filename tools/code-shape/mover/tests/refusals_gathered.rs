//! Refusals of every stage said in one report (docs/versions/0.20.md, "The mover": a dry run reads them all): a cut's
//! refusal leaves its file as it was, and the stages after it go on with the rest.

mod common;

#[test]
fn a_cut_and_a_traits_refusals_are_said_in_one_report() {
    common::refuses("refusals_gathered", "crates/store/src/tally.rs: test ghost: in the test moves, not in the file");
    common::refuses("refusals_gathered", "trait uses: crates/app/src/lib.rs\t40\t1");
}
