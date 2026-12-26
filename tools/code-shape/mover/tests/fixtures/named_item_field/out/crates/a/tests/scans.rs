//! The scans on this tree, by the functions holding their calls.

/// The scans, `<file from the crates' folder>::<function>`, sorted.
const SHORT: [&str; 2] = ["b/src/util.rs::apply", "b/src/util.rs::song"];

#[test]
fn every_scan_names_a_function() {
    assert!(SHORT.iter().all(|s| s.contains(".rs::")));
}
