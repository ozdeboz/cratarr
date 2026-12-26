//! Refusals the write step finds, each of one file, said in one report (docs/versions/0.20.md, "The mover": a
//! dry run reads them all): two traits landing in files already there that declare neither are both named.

mod common;

#[test]
fn two_late_refusals_are_said_in_one_report() {
    common::refuses("late_refusals_gathered", "the file there declares no trait WeightData");
    common::refuses("late_refusals_gathered", "the file there declares no trait DoubleData");
}
