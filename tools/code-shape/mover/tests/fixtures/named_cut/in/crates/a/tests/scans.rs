//! The scans on this tree, by the paths of their files.

use std::path::Path;

/// The scans, `<file from the workspace>::<item>`, sorted.
const LIST: [&str; 3] = [
    "crates/a/src/util.rs::go",
    "crates/a/src/util.rs::keep_tests::keep_is_one",
    "crates/a/src/util.rs::tests::go_is_two",
];

#[test]
fn every_scan_is_in_its_file() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(LIST.windows(2).all(|w| w[0] < w[1]), "LIST sorted, each once");
    for scan in LIST {
        let (file, name) = scan.split_once("::").unwrap();
        let text = std::fs::read_to_string(root.join(file)).unwrap();
        let name = name.rsplit("::").next().unwrap();
        assert!(text.contains(&format!("fn {name}(")), "{scan} is in its file");
    }
}
