//! The dependency lines whose crate nothing in production names any more once the import fixes have made the uses right
//! ([`crate::imports`]): the manifests were written while a use left behind still named it. Cargo's unused-dependency
//! lint says which, for the build it is asked for, so who still reads a crate follows from the builds that leave it
//! unread, as for a use ([`crate::unused`]): none, and its line goes; the tests, and it is theirs; the test helpers, and
//! it is optional, by their feature.

use std::collections::{BTreeMap, BTreeSet};

use toml_edit::{Array, DocumentMut, Item, Value};

use crate::outside::{drop_empty, entries, inline, not_optional, retain_entries, table_at, tidy, widen_line};
use crate::unused::Verdict;
use crate::vis::TEST_UTILS;

/// A line: its manifest and its key.
pub type Line = (String, String);

/// The dependencies cargo says unused on `stderr`, whatever the lint's level.
pub fn unread(stderr: &str) -> BTreeSet<Line> {
    let lines: Vec<&str> = stderr.lines().collect();
    let said = |l: &str| l.split_once(": unused dependency `")?.1.strip_suffix('`').map(String::from);
    let place = |l: &str| Some(l.trim_start().strip_prefix("--> ")?.rsplitn(3, ':').nth(2)?.replace('\\', "/"));
    lines.windows(2).filter_map(|w| Some((place(w[1])?, said(w[0])?))).collect()
}

/// Who still reads each crate the builds leave unread: said by the check of `every` target, nothing does; by the
/// `production` build and by the one with the `helpers` on, the tests; by production alone, the helpers.
pub fn judge(every: &BTreeSet<Line>, production: &BTreeSet<Line>, helpers: &BTreeSet<Line>) -> BTreeMap<Line, Verdict> {
    let of = |l: &Line| match (every.contains(l), helpers.contains(l)) {
        (true, _) => Verdict::Goes,
        (false, true) => Verdict::Tests,
        (false, false) => Verdict::Helpers,
    };
    every.union(production).map(|l| (l.clone(), of(l))).collect()
}

/// The manifest `text` with its line `key` as its readers need it. One listed for a target alone, or optional by the
/// helpers' feature in a crate that has none, is refused.
pub fn relist(text: &str, key: &str, readers: Verdict) -> Result<String, String> {
    let mut doc: DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
    let library = ["dependencies".to_string()];
    let Some(line) = doc.get(&library[0]).and_then(|t| t.get(key)).cloned() else {
        return Err(format!("`{key}` is read by nothing in production, and [dependencies] does not list it; not built yet"));
    };
    if readers == Verdict::Helpers {
        if doc.get("features").and_then(|f| f.get(TEST_UTILS)).is_none() {
            return Err(format!("`{key}` is read by code a feature brings alone, and the crate has no {TEST_UTILS} feature; not built yet"));
        }
        if let Some(have) = table_at(&mut doc, &library).get_mut(key) {
            inline(have);
            if let Some(t) = have.as_inline_table_mut() {
                t.insert("optional", Value::from(true));
            }
            tidy(have);
        }
        let entry = format!("dep:{key}");
        if !entries(&doc, TEST_UTILS).contains(&entry)
            && let Some(list) = table_at(&mut doc, &["features".to_string()]).get_mut(TEST_UTILS).and_then(Item::as_array_mut)
        {
            list.push(entry);
            list.fmt();
        }
    }
    if readers != Verdict::Goes {
        let dev = not_optional(&line);
        // What the helpers' feature turned on of it, its tests have on their own line.
        let on: Array = entries(&doc, TEST_UTILS).iter().filter_map(|e| e.split_once('/')).filter(|(k, _)| *k == key).map(|(_, f)| f).collect();
        let table = table_at(&mut doc, &["dev-dependencies".to_string()]);
        if !table.contains_key(key) {
            table.insert(key, dev);
        }
        if readers == Verdict::Tests && !on.is_empty() {
            let need: DocumentMut = format!("x = {{ workspace = true, features = {on} }}\n").parse().map_err(|e| format!("{e}"))?;
            widen_line(table, key, &need["x"]);
        }
    }
    if readers != Verdict::Helpers {
        table_at(&mut doc, &library).remove(key);
        let names = |e: &str| e.strip_prefix("dep:").unwrap_or_else(|| e.split_once('/').map_or("", |(k, _)| k.trim_end_matches('?'))) == key;
        retain_entries(&mut doc, |_, e| !names(e));
    }
    drop_empty(&mut doc);
    Ok(doc.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAID: &str = "warning: unused workspace dependency `z`\n  --> Cargo.toml:12:1\n   |\nerror: unused dependency `x`\n --> crates\\a\\Cargo.toml:7:1\n  |\n7 | x.workspace = true\nwarning: unused dependency `y-z`\n  --> crates/b/Cargo.toml:10:1\n";

    fn line(manifest: &str, key: &str) -> Line {
        (manifest.to_string(), key.to_string())
    }

    #[test]
    fn an_unused_dependency_is_read_with_its_manifest_and_a_workspaces_is_not() {
        assert_eq!(unread(SAID), [line("crates/a/Cargo.toml", "x"), line("crates/b/Cargo.toml", "y-z")].into());
    }

    #[test]
    fn who_reads_a_crate_follows_from_the_builds_leaving_it_unread() {
        let (none, tests, helpers) = (line("m", "none"), line("m", "tests"), line("m", "helpers"));
        let every = [none.clone()].into();
        let production = [none.clone(), tests.clone(), helpers.clone()].into();
        let want = [(none.clone(), Verdict::Goes), (tests.clone(), Verdict::Tests), (helpers, Verdict::Helpers)].into();
        assert_eq!(judge(&every, &production, &[none, tests].into()), want);
    }

    #[test]
    fn a_line_goes_is_the_tests_or_is_optional() {
        let text = "[features]\ntest-utils = [\"x/test-utils\"]\n\n[dependencies]\nx.workspace = true\ny.workspace = true\n";
        let rows = [
            (Verdict::Goes, "[features]\ntest-utils = []\n\n[dependencies]\ny.workspace = true\n"),
            (
                Verdict::Tests,
                "[features]\ntest-utils = []\n\n[dependencies]\ny.workspace = true\n\n[dev-dependencies]\nx = { workspace = true, features = [\"test-utils\"] }\n",
            ),
            (
                Verdict::Helpers,
                "[features]\ntest-utils = [\"x/test-utils\", \"dep:x\"]\n\n[dependencies]\nx = { workspace = true, optional = true }\ny.workspace = true\n\n[dev-dependencies]\nx.workspace = true\n",
            ),
        ];
        for (readers, want) in rows {
            assert_eq!(relist(text, "x", readers).unwrap(), want, "{readers:?}");
        }
    }

    #[test]
    fn a_line_not_the_librarys_and_a_crate_without_helpers_are_refused() {
        assert!(relist("[target.'cfg(unix)'.dependencies]\nx = \"1\"\n", "x", Verdict::Goes).is_err());
        assert!(relist("[dependencies]\nx = \"1\"\n", "x", Verdict::Helpers).is_err());
    }
}
