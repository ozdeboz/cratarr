//! What the rules' vector tests share (`hold`, `issues`, `label_rules`): each rule's answers are kept in `tests/vectors/` for the
//! other readers, read back to be checked against the rule, and written again only on purpose (`CRATARR_RULES_WRITE=1`).

use std::path::{Path, PathBuf};

fn path(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors").join(file)
}

/// The answers kept in `tests/vectors/<file>`.
pub fn kept(file: &str) -> serde_json::Value {
    let text = std::fs::read_to_string(path(file)).unwrap_or_else(|e| panic!("tests/vectors/{file}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("tests/vectors/{file} reads: {e}"))
}

/// `tests/vectors/<file>` written again with the rule's answers `now`, only with `CRATARR_RULES_WRITE=1`: when a rule changes
/// on purpose.
pub fn write(file: &str, now: &serde_json::Value) {
    if std::env::var("CRATARR_RULES_WRITE").as_deref() != Ok("1") {
        return;
    }
    std::fs::write(path(file), serde_json::to_string_pretty(now).unwrap() + "\n").unwrap();
}
