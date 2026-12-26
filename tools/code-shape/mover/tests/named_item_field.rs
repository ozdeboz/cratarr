//! A guard's row names the function holding what it counts (`<file>::<name>`): a cut file's field or variant of that name,
//! gone to another piece, is not what it means (census 14: library.rs's `fn song` beside a row's field `song`), be the
//! function free or a method. The lists' lines and the strings both follow the function. A list counts production code
//! alone, so its row means the method and no test helper of that name; two methods of one name in two pieces are said, the
//! row kept.

mod common;

#[test]
fn a_row_means_the_function_not_a_field_or_a_variant_of_its_name() {
    let said = common::summary("named_item_field");
    let row = |name: &str| format!("tests/calls.txt\tcrates/a/src/util.rs::{name}\tcrates/b/src/util.rs::{name}");
    let kept = "tests/calls.txt\tcrates/a/src/util.rs\tkept\tsize: several pieces of the cut file hold size";
    assert_eq!(said.lists, [row("apply"), row("credit"), kept.to_string(), row("song")]);
}
