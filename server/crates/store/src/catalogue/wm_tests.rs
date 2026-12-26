//! SCENARIOS-WM's catalogue half: a file's title from its name and the pairing without tags (WM.25), a stamp naming no record,
//! artist or label (WM.5), and the arrival's identity by stronger evidence (WM.8-WM.17, WM.23), on the catalogue's own rows.

/// WM.7 (kind 6): one rule, in rules, where a file's tags become facts. Every server crate's read of a fact field's first value or
/// values (`first("album")`, `all("title")`, … WM.2's list) goes through the rules' `hygiene` (`Field::…`, the library's `fact`, the
/// catalogue's `fact_value`), but for those named here with their reason; the stamps table is one file, and no second list of
/// domains. Red first: no rule, every reader raw.
#[test]
fn fact_fields_are_read_through_one_rule() {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    // Every crate's production code, by its path from `crates/` (the module trees', `code::walk`).
    let files: Vec<(String, String)> = cratarr_test_utils::code::walk(&crates)
        .unwrap()
        .into_iter()
        .map(|(path, code)| (path.strip_prefix(&crates).unwrap().to_string_lossy().replace(char::from(92), "/"), code))
        .collect();
    // Where a raw read stays, by the function reading it (`<file>::<function>`, its file from `crates/`; the 0.20 move carries it
    // where the function goes), and why.
    let allowed: [(&str, &str); 3] = [
        ("discography/src/serve/served_library.rs::song", "song()'s `raw_` album artist: the tag hash's (T-WM-2)"),
        ("base/src/app/renumber_base.rs::by_its_tags", "Renumber's plan: a write, quiet until 0.19's writeback"),
        ("domain/src/naming.rs::layout_of", "the naming inference counts files with a TITLE, a presence and no fact (PL1's `layout_of`, moved from settings.rs)"),
    ];
    let fields = ["album", "title", "albumartist", "albumartists", "artist", "artists", "label", "catalognumber"];
    let song = "discography/src/serve/served_library.rs::song";
    let (mut raw, mut used) = (Vec::new(), std::collections::BTreeSet::new());
    for (name, text) in &files {
        for (n, line) in text.lines().enumerate() {
            let reads = fields.iter().any(|f| line.contains(&format!(".first(\"{f}\")")) || line.contains(&format!(".all(\"{f}\")")));
            let cleaned = ["hygiene", "Field::", "fact(", "fact_value(", "track_title("].iter().any(|m| line.contains(m));
            if !reads || cleaned || name.ends_with("_tests.rs") {
                continue;
            }
            let at = cratarr_test_utils::code::enclosing(text, n).map_or_else(|| name.clone(), |function| format!("{name}::{function}"));
            // song()'s raw reads are its `raw_` ones alone: the tag hash's.
            match allowed.iter().find(|(key, _)| *key == at) {
                Some((key, _)) if *key != song || line.contains("raw_") => {
                    used.insert(*key);
                }
                _ => raw.push(format!("{name}:{}: {}", n + 1, line.trim())),
            }
        }
    }
    assert!(raw.is_empty(), "fact fields read around the one rule:\n{}", raw.join("\n"));
    let unused: Vec<&str> = allowed.iter().map(|(key, _)| *key).filter(|key| !used.contains(key)).collect();
    assert!(unused.is_empty(), "allowed, but no raw read there: take it off: {unused:?}");
    // One stamps table: shared/stamps.json, read by the rules crate; no second list of domains in the server's sources.
    let lists: Vec<&String> = files.iter().filter(|(_, text)| text.contains("\"online\", \"site\"") || text.contains("\"xyz\", \"club\"")).map(|(name, _)| name).collect();
    assert!(lists.is_empty(), "a second list of domains: {lists:?}");
    assert!(cratarr_rules::hygiene::STAMPS.contains("\"domains\""));
}
