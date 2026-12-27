//! The privacy checker's pure rules over its vectors (`vectors/cases.json`, invented names in `vectors/names-replace.txt` and
//! `vectors/names-mailmap.txt`): the name list, the identities, the message's shape, the Reds, the attribution trailers, and a
//! finding as printed, which never shows the name found.

use cratarr_privacy::finding::{Attribution, Finding, Place, Rule};
use cratarr_privacy::list::{ListError, NameList};
use cratarr_privacy::mailmap::Mailmap;
use cratarr_privacy::shape::{self, Landed};
use serde_json::Value;

/// The vectors, built into the tests: data, not the code (`guard`'s rule).
const CASES: &str = include_str!("../vectors/cases.json");
const NAMES: &str = include_str!("../vectors/names-replace.txt");
const MAILMAP: &str = include_str!("../vectors/names-mailmap.txt");

fn cases() -> Value {
    serde_json::from_str(CASES).unwrap()
}

/// A part of the vectors, asserted non-empty first: a red over no cases would pass.
fn part(name: &str) -> Vec<Value> {
    let all = cases()[name].as_array().cloned().unwrap_or_default();
    assert!(!all.is_empty(), "{name}: no cases");
    all
}

fn list() -> NameList {
    NameList::parse(NAMES).expect("the vectors' list reads")
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap()
}

/// `[[line, "rule"], ...]` as (line, rule id).
fn hits(v: &Value) -> Vec<(usize, String)> {
    v.as_array().unwrap().iter().map(|h| (h[0].as_u64().unwrap() as usize, text(&h[1]).to_string())).collect()
}

fn ids(found: Vec<(usize, Rule)>) -> Vec<(usize, String)> {
    found.into_iter().map(|(at, r)| (at, r.id())).collect()
}

#[test]
fn the_name_list_finds_each_pattern_by_its_line() {
    let list = list();
    for c in part("names") {
        assert_eq!(ids(list.find(text(&c["text"]))), hits(&c["hits"]), "{}", c["what"]);
    }
}

#[test]
fn a_list_read_wrong_stops_the_check() {
    for c in part("lists") {
        let line = c["line"].as_u64().map(|l| l as usize);
        let want = match text(&c["error"]) {
            "regex" => ListError::Regex { line: line.unwrap() },
            "unsupported" => ListError::Unsupported { line: line.unwrap() },
            "empty" => ListError::Empty,
            other => panic!("no such error {other}"),
        };
        assert_eq!(NameList::parse(text(&c["text"])).err(), Some(want), "{}", c["what"]);
    }
}

#[test]
fn only_the_mailmaps_proper_identities_are_allowed() {
    let map = Mailmap::parse(MAILMAP);
    for c in part("identities") {
        assert_eq!(map.allows(text(&c["name"]), text(&c["email"])), c["allowed"].as_bool().unwrap(), "{}", c["what"]);
    }
}

#[test]
fn a_message_has_a_short_subject_and_a_blank_line() {
    for c in part("messages") {
        let got: Vec<String> = shape::message(text(&c["text"])).iter().map(Rule::id).collect();
        let want: Vec<String> = c["rules"].as_array().unwrap().iter().map(|r| text(r).to_string()).collect();
        assert_eq!(got, want, "{}", c["what"]);
    }
}

#[test]
fn a_red_is_known_by_its_subject() {
    for c in part("red_subjects") {
        assert_eq!(shape::is_red(text(&c["subject"])), c["red"].as_bool().unwrap(), "{}", c["subject"]);
    }
}

fn strs(v: &Value) -> Vec<&str> {
    v.as_array().unwrap().iter().map(text).collect()
}

/// A part's case's commits as the shape rules read them, handed to `rule`: what a commit leaves out read as none (no id, no
/// list, no `No-Note:`), but its first parent, then the commit before it (`null`: outside the range), and `No-Red:`, then said.
fn with_range<T>(c: &Value, rule: impl FnOnce(&[Landed<'_>]) -> T) -> T {
    let commits = c["commits"].as_array().unwrap();
    let lists: Vec<[Vec<&str>; 6]> =
        commits.iter().map(|l| ["paths", "tests", "red_tests", "reds", "fixes", "notes"].map(|k| l.get(k).map(strs).unwrap_or_default())).collect();
    let range: Vec<Landed<'_>> = commits
        .iter()
        .zip(&lists)
        .enumerate()
        .map(|(i, (l, [paths, tests, red_tests, reds, fixes, notes]))| Landed {
            id: l.get("id").map(text).unwrap_or(""),
            subject: text(&l["subject"]),
            merge: l["merge"].as_bool().unwrap(),
            first_parent: l.get("first_parent").map_or(i.checked_sub(1), |p| p.as_u64().map(|p| p as usize)),
            paths,
            tests,
            red_tests,
            reds,
            fixes,
            no_red: l.get("no_red").is_none_or(|v| v.as_bool().unwrap()),
            notes,
            no_note: l.get("no_note").is_some_and(|v| v.as_bool().unwrap()),
        })
        .collect();
    rule(&range)
}

#[test]
fn code_names_its_tests_and_each_red_is_followed_by_them() {
    for c in part("ranges") {
        assert_eq!(ids(with_range(&c, shape::red_tests)), hits(&c["findings"]), "{}", c["what"]);
    }
}

/// A commit that changes no file names no test (decision 0114; 0.20's *No trailer-only commits*): its tests pass before it as
/// after it, so a test its change forgot goes back into that change, by a replay before it lands.
#[test]
fn a_commit_that_changes_no_file_names_no_test() {
    for c in part("no_change") {
        assert_eq!(ids(with_range(&c, shape::red_tests)), hits(&c["findings"]), "{}", c["what"]);
    }
}

#[test]
fn what_a_person_sees_is_known_by_its_path() {
    for c in part("seen") {
        assert_eq!(shape::seen(text(&c["path"])), c["seen"].as_bool().unwrap(), "{}", c["path"]);
    }
    for c in part("fragments") {
        assert_eq!(shape::is_fragment(text(&c["path"])), c["fragment"].as_bool().unwrap(), "{}", c["path"]);
    }
}

#[test]
fn what_a_person_sees_names_its_release_note() {
    for c in part("release_notes") {
        assert_eq!(ids(with_range(&c, shape::release_notes)), hits(&c["findings"]), "{}", c["what"]);
    }
}

#[test]
fn a_fix_carries_its_reds_issues_and_writes_its_note() {
    for c in part("bug_register") {
        assert_eq!(ids(with_range(&c, shape::bug_register)), hits(&c["findings"]), "{}", c["what"]);
    }
}

#[test]
fn docs_alone_change_no_code() {
    for c in part("docs_only") {
        assert_eq!(shape::docs_only(&strs(&c["paths"])), c["docs"].as_bool().unwrap(), "{}", c["paths"]);
    }
}

#[test]
fn the_attribution_trailers_are_both_in_their_form_and_last() {
    for c in part("attribution") {
        let trailers: Vec<(&str, &str)> = c["trailers"].as_array().unwrap().iter().map(|t| (text(&t[0]), text(&t[1]))).collect();
        let got: Vec<String> = shape::attribution(&trailers, c["by_hand"].as_bool().unwrap())
            .into_iter()
            .map(|a| Rule::Attribution(a).id().trim_start_matches("attribution-").to_string())
            .collect();
        let want: Vec<String> = c["findings"].as_array().unwrap().iter().map(|f| text(f).to_string()).collect();
        assert_eq!(got, want, "{}", c["what"]);
    }
}

#[test]
fn a_messages_names_skip_only_its_trailers_in_their_form() {
    let list = list();
    for c in part("message_names") {
        assert_eq!(ids(shape::message_names(&list, text(&c["text"]))), hits(&c["hits"]), "{}", c["what"]);
    }
}

/// A rule by its id, as the vectors write it.
fn rule(id: &str) -> Rule {
    match id.split_once(':') {
        Some(("name", line)) => Rule::Name { list_line: line.parse().unwrap() },
        _ => match id {
            "identity" => Rule::Identity,
            "attribution-missing" => Rule::Attribution(Attribution::Missing),
            other => panic!("no such rule {other}"),
        },
    }
}

fn place(v: &Value) -> Place {
    match v {
        Value::String(s) if s == "author" => Place::Author,
        Value::String(s) if s == "committer" => Place::Committer,
        Value::Object(o) if o.contains_key("file") => Place::File { path: text(&o["file"]).into(), line: o["line"].as_u64().unwrap() as usize },
        Value::Object(o) if o.contains_key("message") => Place::Message { line: o["message"].as_u64().unwrap() as usize },
        Value::Object(o) if o.contains_key("metadata") => Place::Metadata { path: text(&o["metadata"]).into(), field: text(&o["field"]).into() },
        Value::Object(o) if o.contains_key("release") => Place::Release { what: text(&o["release"]).into() },
        other => panic!("no such place {other}"),
    }
}

#[test]
fn a_finding_names_the_commit_the_place_and_the_rule() {
    for c in part("display") {
        let f = Finding { commit: "abc1234".into(), place: place(&c["place"]), rule: rule(text(&c["rule"])) };
        assert_eq!(f.to_string(), text(&c["shown"]));
    }
}

/// Whatever a name case finds, its findings as printed never hold the text the list matched there.
#[test]
fn a_finding_never_shows_the_name_it_found() {
    let list = list();
    for c in part("names") {
        let at = text(&c["text"]);
        let found = list.find(at);
        if hits(&c["hits"]).is_empty() {
            continue;
        }
        assert!(!found.is_empty(), "{}: found", c["what"]);
        for (line, r) in found {
            let shown = Finding { commit: "abc1234".into(), place: Place::Message { line }, rule: r }.to_string();
            assert!(!shown.is_empty(), "{}: printed", c["what"]);
            let words: Vec<&str> = at.lines().nth(line - 1).unwrap().split_whitespace().collect();
            for w in words.iter().filter(|w| w.len() > 3) {
                assert!(!shown.contains(w), "{}: {shown} shows a word of the line", c["what"]);
            }
        }
    }
}

/// A staged change (the pre-commit hook): its added lines through the name list, shown by `staged`, file and line; a
/// removed line carries nothing out.
#[test]
fn a_staged_change_is_checked_by_its_added_lines() {
    let (list, mailmap) = (list(), Mailmap::parse(MAILMAP));
    let rules = cratarr_privacy::check::Rules { list: &list, mailmap: &mailmap, by_hand: &[], outside: &[] };
    for c in part("staged") {
        let shown: Vec<String> = cratarr_privacy::check::staged_check(text(&c["patch"]), &rules).iter().map(Finding::to_string).collect();
        let want: Vec<String> = c["shown"].as_array().unwrap().iter().map(|s| text(s).to_string()).collect();
        assert_eq!(shown, want, "{}", c["what"]);
    }
}
