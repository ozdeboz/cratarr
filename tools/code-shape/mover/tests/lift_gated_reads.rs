//! A lifted function behind a gate (`cfg(any(test, feature = "test-utils"))`; docs/versions/0.20.md, "The mover":
//! the lifts) reads its source file's items as an ungated one does: each it names is imported where it lands, and a
//! child module's path follows what it names.

mod common;

#[test]
fn a_gated_lift_imports_what_it_reads() {
    common::moves_as_expected("lift_gated_reads");
}
