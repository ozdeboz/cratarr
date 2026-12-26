//! The scans on this tree, by the paths of their files.

use std::path::Path;

/// The scans, `<file from the workspace>::<function>`, sorted.
const LIST: [&str; 2] = [
    "crates/a/src/zed.rs::y",
    "crates/b/src/kinds.rs::x",
];

/// Where the kinds are, with why.
const KINDS: (&str, &str) = ("crates/b/src/kinds.rs", "the kinds");

/// Where the kinds are, from the crates' folder.
const SHORT: &str = "b/src/kinds.rs";

/// Not a file's path: a folder, and words around one.
const OTHERS: [&str; 2] = ["crates/a/src", "see crates/a/src/kinds.rs"];

#[test]
fn every_listed_file_is_there() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(LIST.windows(2).all(|w| w[0] < w[1]), "LIST sorted, each once");
    for path in LIST.iter().map(|s| s.split("::").next().unwrap()).chain([KINDS.0]) {
        assert!(root.join(path).is_file(), "{path} is there");
    }
    assert_eq!(KINDS.0, "crates/b/src/kinds.rs");
    assert!(root.join("crates").join(SHORT).is_file());
    assert!(root.join(OTHERS[0]).is_dir() && OTHERS[1].starts_with("see "));
}
