//! Plan rows naming no unit of the file the index reads: every one is refused, each on its own line, in one run.

mod common;

#[test]
fn every_plan_row_naming_no_unit_is_refused_at_once() {
    common::refuses_only(
        "plan_not_units",
        "crates/a/src/util.rs#util/nowhere().: in the plan, not a unit of the file the index reads\ncrates/a/src/util.rs#util/elsewhere().: in the plan, not a unit of the file the index reads",
    );
}
