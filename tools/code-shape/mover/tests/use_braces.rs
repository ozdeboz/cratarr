//! Uses with braces: when every leaf gets one new prefix the shared part changes in place; when leaves part ways, the
//! ones needing a new path leave as uses of their own, the rest staying as written.

mod common;

#[test]
fn a_use_with_braces_changes_in_place_or_splits_where_its_leaves_part() {
    common::moves_as_expected("use_braces");
}
