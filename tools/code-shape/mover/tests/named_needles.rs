//! A test's include of a cut file, its own or another file's, reads what the test asks of it: it leads to the one piece
//! whose production code holds every string the test's function holds that the file's production code holds, where
//! the test's own piece holds none of that code or the path would stay as written.

mod common;

#[test]
fn an_include_leads_to_the_piece_holding_what_its_test_reads() {
    common::summary("named_needles");
    let util = std::fs::read_to_string(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("named_needles/crates/a/src/util.rs")).unwrap();
    assert!(util.contains("include_str!(\"../../b/src/util.rs\").contains(\"Ok(2)\")"), "a's own include, its test staying, reads go's piece: {util}");
}
