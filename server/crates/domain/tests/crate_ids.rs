//! A crate's id is a type of its own (0.19's first half, SCENARIOS-S3 I6): `CrateId` (`ids.rs`), a crate made (`c` and a number
//! from the clock), one every account has by name, or one made when asked for (a genre's, a like's). The crates' own code, the
//! crates crate and the store's crates file, takes none as text: no function's parameter called `id` or `crate_id` typed `String`
//! or `&str`, alone or optional. (Their `ids` are songs' and albums', and their closures' and views' `id`s are songs', albums' or
//! the wire's: they stay.) The rules keep the plain text (`CrateDef`, I1's rule); the store wraps it.

use std::path::{Path, PathBuf};

/// A crate's names, as its code calls one.
const NAMES: [&str; 2] = ["id", "crate_id"];

/// The store's crates file, found by a function of its own wherever a move puts it (its own file, or the crates crate's).
const STORES_OWN: &str = "fn image_crate(file: &str)";

/// The functions the 0.20 move brings into the crates' code, wherever they stand: the store's read of a crate's last change
/// logged (the crates' data trait's), and the change log's under it.
const BROUGHT: [&str; 1] = ["crate_logged"];

/// The crates' own code: every file of the crates crate, the store's crates file, and the signature of each function the move
/// brings in (from its `fn ` to its body).
fn crates_code() -> Vec<(PathBuf, String)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut all = cratarr_test_utils::code::walk(crates.join("crates/src")).unwrap();
    let found = cratarr_test_utils::code::functions(&crates, STORES_OWN).unwrap();
    assert_eq!(found.len(), 1, "the store's crates file, by its {STORES_OWN}: {:?}", found.iter().map(|(f, _)| f).collect::<Vec<_>>());
    let store = found[0].0.canonicalize().unwrap();
    if !all.iter().any(|(f, _)| f.canonicalize().is_ok_and(|f| f == store)) {
        all.push((store.clone(), cratarr_test_utils::code::whole(&store).unwrap()));
    }
    for name in BROUGHT {
        let found = cratarr_test_utils::code::functions(&crates, &format!("fn {name}(")).unwrap();
        assert!(!found.is_empty(), "fn {name}, brought in");
        all.extend(found.into_iter().map(|(file, text)| (file, text[..text.find('{').unwrap_or(text.len())].to_string())));
    }
    all
}

/// A crate taken as text in `code`'s functions' parameters.
fn bare(code: &str) -> Vec<String> {
    cratarr_test_utils::code::parameters(code).into_iter().flat_map(|p| cratarr_test_utils::code::bare_strings(&format!("{p},"), &NAMES)).collect()
}

#[test]
fn the_crates_code_takes_no_crate_as_text() {
    let all = crates_code();
    assert!(all.len() > 3, "the crates' code: {:?}", all.iter().map(|(f, _)| f).collect::<Vec<_>>());
    let left: Vec<String> = all.iter().flat_map(|(file, code)| bare(code).into_iter().map(move |b| format!("{}: {b}", file.display()))).collect();
    assert!(left.is_empty(), "a crate taken as text:\n{}", left.join("\n"));
}

#[test]
fn a_functions_parameters_are_read() {
    let code = "pub struct V { pub id: String }\nasync fn a(&self, id: &str, x: i64) {}\nfn b<T: Fn(&str) -> Result<()>>(\n    id: Option<&str>,\n    t: T,\n) {}\nlet f = |id: &str| 1;\nfn c(ids: &[String]) {}";
    assert_eq!(bare(code), ["id: &str", "id: Option<&str>"]);
}
