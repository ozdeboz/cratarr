//! The git side read by pure parsers, and the check over a range of commits as read, by the vectors' invented names.

use cratarr_privacy::check::{self, Read, Rules};
use cratarr_privacy::commit::{self, Added, Commit, Person};
use cratarr_privacy::list::NameList;
use cratarr_privacy::mailmap::Mailmap;

const NAMES: &str = include_str!("../vectors/names-replace.txt");
const MAILMAP: &str = include_str!("../vectors/names-mailmap.txt");

/// The attribution trailers in their form, their words with one letter escaped (the list flags them in every file).
const CO: &str = "Co-\x41uthored-By: Cl\x61ude Opus 5.5 <noreply@\x61nthropic.com>";
const SESSION: &str = "Cl\x61ude-Session: https://cl\x61ude.ai/code/session_01A";

const PATCH: &str = "diff --git a/src/x.rs b/src/x.rs
index 1111111..2222222 100644
--- a/src/x.rs
+++ b/src/x.rs
@@ -3,0 +4,2 @@ fn old_context() {
+#[test]
+fn a_thing_holds() {
@@ -10 +12 @@ impl X {
-old
+new line
diff --git a/img.png b/img.png
index 3333333..4444444 100644
Binary files a/img.png and b/img.png differ
diff --git a/gone.rs b/gone.rs
deleted file mode 100644
index 5555555..0000000
--- a/gone.rs
+++ /dev/null
@@ -1 +0,0 @@
-fn gone_away() {}
diff --git a/web/tests/shows.test.ts b/web/tests/shows.test.ts
new file mode 100644
index 0000000..6666666
--- /dev/null
+++ b/web/tests/shows.test.ts
@@ -0,0 +1,2 @@
+test('the page shows it', async () => {
+  it(\"names each row\", () => {});
";

#[test]
fn a_log_record_is_its_fields() {
    let text = "a1\x00\x00Pat Example\x00pat@example.org\x00Builder Bot\x00bot@example.org\x00Red: one\n\nwhy\n\x1e\nb2\x00a1 c3\x00Pat\x00p@x\x00Pat\x00p@x\x00Merge\n\x1e\n";
    let got = commit::parse_log(text);
    let want = vec![
        Commit {
            id: "a1".into(),
            parents: vec![],
            author: Person { name: "Pat Example".into(), email: "pat@example.org".into() },
            committer: Person { name: "Builder Bot".into(), email: "bot@example.org".into() },
            message: "Red: one\n\nwhy\n".into(),
        },
        Commit {
            id: "b2".into(),
            parents: vec!["a1".into(), "c3".into()],
            author: Person { name: "Pat".into(), email: "p@x".into() },
            committer: Person { name: "Pat".into(), email: "p@x".into() },
            message: "Merge\n".into(),
        },
    ];
    assert_eq!(got, want);
}

#[test]
fn trailers_are_key_and_value() {
    let got = commit::parse_trailers("Red-Test: a_thing_holds\nNo-Red: a reason: with a colon\n\nnot a trailer\n");
    assert_eq!(got, vec![("Red-Test".to_string(), "a_thing_holds".to_string()), ("No-Red".to_string(), "a reason: with a colon".to_string())]);
}

#[test]
fn a_patch_gives_its_added_lines_by_their_new_numbers() {
    let at = |path: &str, line, text: &str| Added { path: path.into(), line, text: text.into() };
    assert_eq!(
        commit::added_lines(PATCH),
        vec![
            at("src/x.rs", 4, "#[test]"),
            at("src/x.rs", 5, "fn a_thing_holds() {"),
            at("src/x.rs", 12, "new line"),
            at("web/tests/shows.test.ts", 1, "test('the page shows it', async () => {"),
            at("web/tests/shows.test.ts", 2, "  it(\"names each row\", () => {});"),
        ]
    );
}

#[test]
fn a_patch_gives_every_path_it_changes() {
    assert_eq!(commit::paths(PATCH), vec!["src/x.rs", "img.png", "gone.rs", "web/tests/shows.test.ts"]);
}

#[test]
fn a_patch_names_the_tests_it_adds_or_changes() {
    assert_eq!(commit::tests_named(PATCH), vec!["old_context", "a_thing_holds", "the page shows it", "names each row"]);
}

fn person(name: &str, email: &str) -> Person {
    Person { name: name.into(), email: email.into() }
}

fn read(id: &str, parent: Option<&str>, author: Person, message: &str, patch: &str, shaped: bool) -> Read {
    let committer = author.clone();
    let trailers = message.trim_end().rsplit_once("\n\n").map(|(_, last)| commit::parse_trailers(last)).unwrap_or_default();
    Read {
        commit: Commit { id: id.into(), parents: parent.map(|p| vec![p.to_string()]).unwrap_or_default(), author, committer, message: message.into() },
        trailers,
        patch: patch.into(),
        shaped,
        noted: false,
        kept: Vec::new(),
    }
}

fn change(path: &str, line: usize, text: &str) -> String {
    format!("diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -{line},0 +{line} @@\n+{text}\n")
}

/// A range of six, oldest first, read twice: for privacy (author, committer, attribution, message, files) and for the commit
/// rules, which know no name. c3 is before the baseline (neither its attribution nor its form is read); d4 is by hand (no
/// attribution) but changes code with no Red-Test; e5 changes the page with no release note, f6 says why not.
#[test]
fn a_range_is_checked_commit_by_commit() {
    let (list, mailmap) = (NameList::parse(NAMES).unwrap(), Mailmap::parse(MAILMAP));
    let by_hand = vec!["pat@example.org".to_string()];
    let rules = Rules { list: &list, mailmap: &mailmap, by_hand: &by_hand, outside: &[] };
    let bot = person("Builder Bot", "bot@example.org");
    let mut a1 = read("a1", Some("a0"), bot.clone(), "Red: one\n\nnear Vermilion Tower\n", &change("src/x.rs", 4, "fn a_thing_holds() { /* signed Quillon Marsh */ }"), true);
    a1.commit.committer = person("Stranger", "someone@example.net");
    let b2 = read("b2", Some("a1"), bot, &format!("One\n\nwhy\n\nRed-Test: a_thing_holds\n{CO}\n{SESSION}\n"), &change("src/y.rs", 1, "fine"), true);
    let long = "A subject far longer than the seventy-two characters a subject may have, before";
    let c3 = read("c3", Some("b2"), person("Pat Example", "pat@old.example.org"), &format!("{long}\n"), &change("src/z.rs", 1, "fine"), false);
    let d4 = read("d4", Some("c3"), person("Pat Example", "pat@example.org"), "By hand\n\nno trailers\n", &change("src/w.rs", 1, "fine"), true);
    let e5 = read("e5", Some("d4"), person("Builder Bot", "bot@example.org"), &format!("The page\n\nwhy\n\nRed-Test: a_thing_holds\n{CO}\n{SESSION}\n"), &change("web/src/lib/Player.svelte", 1, "fine"), true);
    let f6 = read("f6", Some("e5"), person("Builder Bot", "bot@example.org"), &format!("The page again\n\nwhy\n\nRed-Test: a_thing_holds\nNo-Note: a spacing fix\n{CO}\n{SESSION}\n"), &change("web/src/lib/Player.svelte", 2, "fine"), true);
    let range = [a1, b2, c3, d4, e5, f6];
    assert_eq!(shown(&check::commits(&range, true)), vec!["d4 message: no-red-test", "e5 message: no-note"]);
    assert_eq!(
        shown(&check::check(&range, &rules)),
        vec![
            "a1 committer: identity",
            "a1 message: attribution-missing",
            "a1 message:3: name:7",
            "a1 src/x.rs:4: name:2",
            "c3 author: identity",
            "c3 committer: identity",
        ]
    );
}

fn shown(found: &[cratarr_privacy::finding::Finding]) -> Vec<String> {
    found.iter().map(ToString::to_string).collect()
}

/// The release note is asked of the project's own commits, on its own machines; elsewhere the other rules alone.
#[test]
fn a_release_note_is_asked_on_the_projects_machines_alone() {
    let someone = || person("Someone Outside", "someone@example.net");
    let page = read("a1", Some("a0"), someone(), "The page\n\nwhy\n", &change("web/src/lib/Player.svelte", 1, "fine"), true);
    let fix = Read { noted: true, ..read("b2", Some("a1"), someone(), "A fix\n\nwhy\n\nFixes: #7\nRed: 0123456789ab\nNo-Red: words\n", &change("web/src/lib/Player.svelte", 2, "fine"), true) };
    let range = [page, fix];
    assert_eq!(shown(&check::commits(&range, true)), vec!["a1 message: no-red-test", "a1 message: no-note", "b2 message: no-note", "b2 message: fix-no-fragment"]);
    assert_eq!(shown(&check::commits(&range, false)), vec!["a1 message: no-red-test"]);
}

/// A commit whose parent isn't there (a release's one commit in a public clone) is a snapshot, no change with a test: its
/// message's form alone is read.
#[test]
fn a_snapshot_is_read_by_its_messages_form_alone() {
    let long = "A subject far longer than the seventy-two characters a subject may have, before";
    let at = |parent| read("a1", parent, person("Pat Example", "pat@example.org"), &format!("{long}\n"), &change("web/src/lib/Player.svelte", 1, "fine"), true);
    assert_eq!(shown(&check::commits(&[at(None)], true)), vec!["a1 message:1: subject-long"]);
    assert_eq!(shown(&check::commits(&[at(Some("a0"))], true)), vec!["a1 message:1: subject-long", "a1 message: no-red-test", "a1 message: no-note"]);
}

/// An author taken in from outside is one of the mailmap's, and asked for no attribution, whatever lines their tools leave;
/// anyone else is, one by hand with one of the two lines too.
#[test]
fn an_author_from_outside_is_asked_for_no_attribution() {
    let (list, mailmap) = (NameList::parse(NAMES).unwrap(), Mailmap::parse(MAILMAP));
    let email = vec!["pat@example.org".to_string()];
    let theirs = |message: &str| [read("a1", Some("a0"), person("Pat Example", "pat@example.org"), message, &change("src/x.rs", 1, "fine"), true)];
    let one_line = format!("One\n\nwhy\n\n{CO}\n");
    let found = |message: &str, by_hand: &[String], outside: &[String]| shown(&check::check(&theirs(message), &Rules { list: &list, mailmap: &mailmap, by_hand, outside }));
    for message in ["One\n\nwhy\n", one_line.as_str()] {
        assert_eq!(found(message, &[], &email), Vec::<String>::new());
    }
    assert_eq!(found("One\n\nwhy\n", &[], &[]), vec!["a1 message: attribution-missing"]);
    assert_eq!(found(&one_line, &email, &[]), vec!["a1 message: attribution-count"]);
}

/// The bug register's rules read only the commits after their start (`scripts/notes-baseline`): a fix with `Fixes:` and a
/// `No-Note:`, naming no Red and no release note, is two findings after it and none before it, or where there is none.
#[test]
fn the_bug_register_reads_only_the_commits_after_its_start() {
    let message = format!("The player keeps its place\n\nwhy\n\nFixes: #7\nRed-Test: a_thing_holds\nNo-Note: written whole\n{CO}\n{SESSION}\n");
    let patch = change("web/src/lib/Player.svelte", 1, "fine");
    let found = |noted: bool| -> Vec<String> {
        let fix = Read { noted, ..read("a1", Some("a0"), person("Builder Bot", "bot@example.org"), &message, &patch, true) };
        shown(&check::commits(&[fix], true))
    };
    assert_eq!(found(false), Vec::<String>::new(), "before the start");
    assert_eq!(found(true), vec!["a1 message: fixes-unmatched", "a1 message: fix-no-fragment"], "after it");
}

/// A finding the repository keeps on a landed commit (`Read::kept`, `scripts/privacy-known`) is not shown: that rule's alone,
/// by its id; the commit's other shape findings still are, and a name's or an identity's is never kept. c3 names its Red's
/// test changing no file, as a commit landed before that rule did (0.20's *No trailer-only commits*).
#[test]
fn a_kept_finding_is_its_rules_alone_and_never_a_name() {
    let (list, mailmap) = (NameList::parse(NAMES).unwrap(), Mailmap::parse(MAILMAP));
    let rules = Rules { list: &list, mailmap: &mailmap, by_hand: &[], outside: &[] };
    let bot = person("Builder Bot", "bot@example.org");
    let a1 = read("a1", Some("a0"), bot.clone(), &format!("Red: one\n\nwhy\n\n{CO}\n{SESSION}\n"), &change("src/x.rs", 4, "fn a_thing_holds() {}"), true);
    let b2 = read("b2", Some("a1"), bot.clone(), &format!("One\n\nwhy\n\nRed-Test: a_thing_holds\n{CO}\n{SESSION}\n"), &change("src/y.rs", 1, "fine"), true);
    let long = "A subject far longer than the seventy-two characters a subject may have, after";
    let mut c3 = read("c3", Some("b2"), bot, &format!("{long}\n\nnear Vermilion Tower\n\nRed: a1\nRed-Test: a_thing_holds\n{CO}\n{SESSION}\n"), "", true);
    c3.commit.committer = person("Stranger", "someone@example.net");
    let kept = |kept: &[&str]| -> (Vec<String>, Vec<String>) {
        let range = [a1.clone(), b2.clone(), Read { kept: kept.iter().map(ToString::to_string).collect(), ..c3.clone() }];
        (shown(&check::commits(&range, true)), shown(&check::check(&range, &rules)))
    };
    let form = ["c3 message:1: subject-long", "c3 message: red-test-no-change"];
    let private = ["c3 committer: identity", "c3 message:3: name:7"];
    let all = |form: &[&str]| (form.iter().map(ToString::to_string).collect::<Vec<_>>(), private.iter().map(ToString::to_string).collect::<Vec<_>>());
    assert_eq!(kept(&[]), all(&form), "none kept");
    assert_eq!(kept(&["red-test-no-change"]), all(&form[..1]), "its rule's alone");
    assert_eq!(kept(&["red-test-no-change", "subject-long", "identity", "name:7"]), all(&[]), "never a name or an identity");
}

/// The kept findings' file (`scripts/privacy-known`) read by commit: a line a full id, a rule's id and why, `#` comments and
/// blank lines skipped; a line in another form (a short id, no why, an id git would not print) refused by its number.
#[test]
fn kept_findings_are_read_by_commit_and_a_line_read_wrong_is_refused() {
    let (a, b) = ("a".repeat(40), "0123456789abcdef0123456789abcdef01234567");
    let text = format!("# kept\n\n{a} red-test-no-change landed before the rule\n{a} subject-long  landed before it too\n{b} red-test-no-change its green named the fixture\n");
    let kept = check::known(&text).unwrap();
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[a.as_str()], vec!["red-test-no-change", "subject-long"]);
    assert_eq!(kept[b], vec!["red-test-no-change"]);
    assert_eq!(check::known(&format!("# kept\n{} red-test-no-change a short id\n", &b[..9])), Err(2));
    assert_eq!(check::known(&format!("{a} red-test-no-change\n")), Err(1), "no why");
    assert_eq!(check::known(&format!("{} red-test-no-change by hand\n", a.to_uppercase())), Err(1), "as git prints it");
}

/// A file's text before it goes out (`--file`, an issue's report): every line through the list, a `#` line too (a Markdown
/// heading, where a message's would be a comment), each by its line; shown by `file`.
#[test]
fn a_files_text_is_read_line_by_line_its_headings_too() {
    let (list, mailmap) = (NameList::parse(NAMES).unwrap(), Mailmap::parse(MAILMAP));
    let rules = Rules { list: &list, mailmap: &mailmap, by_hand: &[], outside: &[] };
    let shown = |text: &str| -> Vec<String> { check::file_check(text, &rules).iter().map(ToString::to_string).collect() };
    assert_eq!(shown("# Steps\n\nnothing private here\n"), Vec::<String>::new());
    assert_eq!(shown("# Seen near Vermilion Tower\n\nsigned Quillon Marsh\n"), vec!["file message:1: name:7", "file message:3: name:2"]);
}

#[test]
fn a_half_configured_check_fails_closed() {
    let none = |_: &str| Vec::new();
    assert_eq!(check::settings(&none), Ok(None), "another machine's to make");
    let mailmap_only = |k: &str| if k == check::MAILMAP_KEY { vec!["/m".to_string()] } else { Vec::new() };
    assert_eq!(check::settings(&mailmap_only), Err("no privacy list configured".to_string()));
    let list_only = |k: &str| if k == check::LIST_KEY { vec!["/l".to_string()] } else { Vec::new() };
    assert_eq!(check::settings(&list_only), Err("no privacy mailmap configured".to_string()));
    let all = |k: &str| match k {
        check::LIST_KEY => vec!["/l".to_string()],
        check::MAILMAP_KEY => vec!["/m".to_string()],
        check::BY_HAND_KEY => vec!["a@x".to_string(), "b@x".to_string()],
        check::OUTSIDE_KEY => vec!["c@x".to_string()],
        _ => Vec::new(),
    };
    assert_eq!(check::settings(&all), Ok(Some(check::Settings { list: "/l".into(), mailmap: "/m".into(), by_hand: vec!["a@x".into(), "b@x".into()], outside: vec!["c@x".into()] })));
}

#[test]
fn an_author_ident_is_its_name_and_email() {
    assert_eq!(commit::parse_ident("Pat Example <pat@example.org> 1796728702 +0100\n"), person("Pat Example", "pat@example.org"));
}

/// One message before its commit, read twice as a range is: its form (no Red-Test: that reads the change), and its identity,
/// attribution and names; a good one and one by hand pass.
#[test]
fn a_message_alone_is_checked_before_its_commit() {
    let (list, mailmap) = (NameList::parse(NAMES).unwrap(), Mailmap::parse(MAILMAP));
    let by_hand = vec!["pat@example.org".to_string()];
    let rules = Rules { list: &list, mailmap: &mailmap, by_hand: &by_hand, outside: &[] };
    let private = |message: &str, author: Person| -> Vec<String> {
        let trailers = message.trim_end().rsplit_once("\n\n").map(|(_, last)| commit::parse_trailers(last)).unwrap_or_default();
        shown(&check::message_check(message, &trailers, &author, &rules))
    };
    let good = format!("One\n\nwhy\n\n{CO}\n{SESSION}\n");
    assert_eq!(private(&good, person("Builder Bot", "bot@example.org")), Vec::<String>::new());
    assert_eq!(shown(&check::message_form(&good)), Vec::<String>::new());
    assert_eq!(private("By hand\n\nno trailers\n", person("Pat Example", "pat@example.org")), Vec::<String>::new());
    let long = "A subject far longer than the seventy-two characters a subject may have, before";
    let wrong = format!("{long}\nnear Vermilion Tower\n");
    assert_eq!(private(&wrong, person("Stranger", "someone@example.net")), vec!["new author: identity", "new message: attribution-missing", "new message:2: name:7"]);
    assert_eq!(shown(&check::message_form(&wrong)), vec!["new message:1: subject-long", "new message:2: no-blank-line"]);
}
