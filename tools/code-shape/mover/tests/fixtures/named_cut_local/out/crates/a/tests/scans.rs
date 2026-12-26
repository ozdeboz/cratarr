//! The scans on this tree, by the paths of their files.

use std::path::Path;

/// The scans, `<file from the workspace>::<item>`.
const LIST: [&str; 1] = ["crates/b/src/util.rs::twice"];

#[test]
fn every_scan_is_in_its_file() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for scan in LIST {
        let (file, name) = scan.split_once("::").unwrap();
        let text = std::fs::read_to_string(root.join(file)).unwrap();
        assert!(text.contains(&format!("fn {name}(")), "{scan} is in its file");
    }
}
