//! A test's own made-up file named by a cut file's path, bare (kept: several production pieces) and with an item after
//! it (`<file>::<name>`) in one function: the item's string stays as its path's does, as the two name one made-up
//! file, and the run says so.

mod common;

#[test]
fn an_items_path_beside_its_files_kept_path_stays() {
    let said = common::summary("named_fixture_kept");
    let several = "several production pieces: crates/b/src/util.rs, crates/c/src/util.rs";
    let at = |line: u32, what: &str| format!("crates/a/tests/scan_fixture.rs:{line}\t{what}");
    assert_eq!(
        said.kept,
        [
            format!("crates/a/src/place.rs:4\tcrates/a/src/util.rs\t{several}"),
            at(10, &format!("crates/a/src/util.rs\t{several}")),
            at(11, "crates/a/src/util.rs\tan item's path beside its file's, kept"),
        ]
    );
}
