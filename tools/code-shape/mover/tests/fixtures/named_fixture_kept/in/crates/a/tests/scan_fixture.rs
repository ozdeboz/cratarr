//! A scan's own test, by a file it makes up: the scan names what it finds by its file's path.

/// What the scan finds in `files`: their `go`.
fn found(files: &[&str]) -> Vec<String> {
    files.iter().map(|f| format!("{f}::go")).collect()
}

#[test]
fn a_made_up_file_answers_by_its_path() {
    let found = found(&["crates/a/src/util.rs"]);
    assert_eq!(found, ["crates/a/src/util.rs::go"]);
}
