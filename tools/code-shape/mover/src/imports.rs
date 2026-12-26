//! The import fixes (docs/versions/0.20.md, "The mover": a loop applying the compiler's import fixes where it names one
//! candidate, the move ending with no warnings). Once the files are written, `cargo check` runs on the moved workspace
//! and its diagnostics are read as JSON. In the files the move wrote, a name the compiler cannot find is imported where
//! it names exactly one candidate, and a use left unread goes, or takes the gate of the tests still reading it
//! ([`crate::unused`]), as a dependency's line does with its last use ([`crate::unread_lines`]); then again, until a
//! round changes nothing. A name with several candidates or none is left for the check to report, as is any file the
//! move did not write.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::unread_lines;
use crate::unused;
use crate::vis::TEST_UTILS;

/// The rounds the loop runs at most: each fix can only uncover the next (an import added, then found unused), so a
/// move needing more is refused rather than looping.
const ROUNDS: usize = 8;

/// One fix: the file (as the move wrote it, from the workspace's root), the bytes it replaces, and their new text.
pub type Fix = (String, usize, usize, String);

/// The fixes made to the moved workspace at `root`, in the files `written` (paths from the root): a line per fix, and
/// per round what its check read ([`seen`]), so a round ending the loop with nothing to fix shows why. `check` is the
/// command the check runs by, its flags after it (`{root}` in it the workspace's path: a container's mount, as where
/// the move is compiled after); empty, `cargo`; `none`, no loop, the move left as written. A move whose last round
/// reads a [`DENIED`] lint's warning in a file it wrote is refused.
pub fn fix(root: &Path, written: &BTreeSet<String>, check: &str) -> Result<Vec<String>, String> {
    let command: Vec<String> = match check.trim() {
        "" => vec!["cargo".to_string()],
        "none" => return Ok(vec!["skipped, as --check none says".to_string()]),
        words => words.split_whitespace().map(|w| w.replace("{root}", &root.display().to_string())).collect(),
    };
    let run = |args: &[String]| -> Result<Built, String> {
        let out = Command::new(&command[0])
            .args(&command[1..])
            .args(args)
            .current_dir(root)
            .env("CARGO_TARGET_DIR", root.join("target"))
            .output()
            .map_err(|e| format!("{} {} for the import fixes: {e}", command.join(" "), args.join(" ")))?;
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        Ok(Built { stdout: text(&out.stdout), stderr: text(&out.stderr), ok: out.status.success(), code: out.status.code() })
    };
    let words = |w: &str| w.split_whitespace().map(String::from).collect::<Vec<_>>();
    // Every target with each crate's test helpers on, whoever above turns them on; the production build; and that with
    // the helpers on, asked only where production leaves a crate unread. Each crate is read whatever stops another.
    let helpers = helpers_of(&run(&words("metadata --no-deps --format-version 1"))?.stdout);
    let on = if helpers.is_empty() { Vec::new() } else { vec!["--features".to_string(), helpers.join(",")] };
    let checked = |what: &str| words(&format!("check --workspace {what} --keep-going --message-format=json --quiet"));
    let production = checked("--lib --bins");
    let (every, helped) = ([checked("--all-targets"), on.clone()].concat(), [production.clone(), on].concat());
    let read = |file: &str| std::fs::read_to_string(root.join(file)).map_err(|e| format!("{file}: {e}"));
    let mut said = Vec::new();
    for round in 1..=ROUNDS {
        let all = run(&every)?;
        let mut fixes = missing(&all.stdout, written);
        let mut gates = Vec::new();
        let mut stopped = None;
        // What a build that fails says unread is not all of it: what it misses first, or the lines that stop it.
        let mut lines = if unused::failed(&all.stdout) { BTreeMap::new() } else { unread_lines::judge(&unread_lines::unread(&all.stderr), &BTreeSet::new(), &BTreeSet::new()) };
        if !unused::failed(&all.stdout) {
            let built = run(&production)?;
            fixes.extend(missing(&built.stdout, written));
            if !unused::failed(&built.stdout) {
                let (all_said, built_said) = (unused::warnings(&all.stdout, written), unused::warnings(&built.stdout, written));
                let (edits, told) = unused::edits(&all_said, &built_said, (all.ok, built.ok), &read)?;
                fixes.extend(edits);
                gates = told;
            }
            let unread = unread_lines::unread(&built.stderr);
            if fixes.is_empty() && lines.is_empty() && !unread.is_empty() {
                lines = unread_lines::judge(&BTreeSet::new(), &unread, &unread_lines::unread(&run(&helped)?.stderr));
            }
            stopped = built.unexplained(&production);
        }
        said.extend(seen(&all.stdout, written, round, fixes.len(), all.code));
        said.extend(gates);
        if fixes.is_empty() && lines.is_empty() {
            if let Some(why) = all.unexplained(&every).or(stopped) {
                return Err(format!("the import fixes: {} {why}, in round {round}", command.join(" ")));
            }
            let denied = denied(&all.stdout, written);
            if !denied.is_empty() {
                return Err(format!("the import fixes: the move leaves warnings saying it changed what code means:\n{}", denied.join("\n")));
            }
            return Ok(said);
        }
        apply(root, &fixes, &mut said)?;
        for ((manifest, key), readers) in lines {
            let text = unread_lines::relist(&read(&manifest)?, &key, readers).map_err(|e| format!("{manifest}: {e}"))?;
            std::fs::write(root.join(&manifest), text).map_err(|e| format!("{manifest}: {e}"))?;
            said.push(format!("{manifest}\tread by {}\t{key}", readers.who()));
        }
    }
    // Each round's line and fixes, so a refusal says what kept changing.
    Err(format!("the import fixes: still changing after {ROUNDS} rounds:\n{}", said.join("\n")))
}

/// What a check answered: its JSON output, what it said beside, and how it ended.
struct Built {
    stdout: String,
    stderr: String,
    ok: bool,
    code: Option<i32>,
}

impl Built {
    /// Why the check asked by `args` failed where nothing it read says ([`unexplained`]): the end of what it said.
    fn unexplained(&self, args: &[String]) -> Option<String> {
        if !unexplained(&self.stdout, self.ok) {
            return None;
        }
        let mut tail: Vec<&str> = self.stderr.lines().rev().take(20).collect();
        tail.reverse();
        let code = self.code.map_or_else(|| "none".to_string(), |c| c.to_string());
        Some(format!("{} failed (exit {code}), no compiler error read:\n{}\n", args.join(" "), tail.join("\n")))
    }
}

/// Whether a check failed with nothing it read saying why: cargo's exit not a success, and no compiler error in its
/// JSON output (a build script, the linker or a tool failing before a crate is read), which a round reading no fix
/// would pass as a move needing none.
fn unexplained(stdout: &str, ok: bool) -> bool {
    let mut errors = stdout.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok());
    !ok && !errors.any(|v| v["reason"] == "compiler-message" && v["message"]["level"] == "error")
}

/// The lints whose warnings in a file the move wrote fail it: each says the move changed what the code means, not
/// only how it reads (`IN => ..` with the const `IN` left unimported binds anything).
const DENIED: [&str; 3] = ["unreachable_patterns", "unused_variables", "non_snake_case"];

/// The warnings of [`DENIED`] lints the check read in cargo's JSON output `stdout`, in the files `written`: each by its
/// file, line and lint.
fn denied(stdout: &str, written: &BTreeSet<String>) -> Vec<String> {
    let mut out = Vec::new();
    for message in compiler_messages(stdout) {
        let Some(lint) = message["code"]["code"].as_str().filter(|c| message["level"] == "warning" && DENIED.contains(c)) else { continue };
        let spans = message["spans"].as_array().map(Vec::as_slice).unwrap_or_default();
        let span = spans.iter().find(|s| s["is_primary"] == true).or_else(|| spans.first());
        let file = span.and_then(|s| s["file_name"].as_str()).unwrap_or("?").replace('\\', "/");
        if written.contains(&file) {
            out.push(format!("{file}:{}\t{lint}", span.and_then(|s| s["line_start"].as_u64()).unwrap_or(0)));
        }
    }
    out
}

/// The compiler's messages in cargo's JSON output `stdout`, each line's `message`, in order.
pub fn compiler_messages(stdout: &str) -> impl Iterator<Item = Value> + '_ {
    stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|v| v["reason"] == "compiler-message")
        .map(|mut v| v["message"].take())
}

/// What a round's check read in cargo's JSON output `stdout`: a line of its counts (the fixes it makes, the errors, the
/// unused imports and those outside the files `written`, cargo's exit code), then the first errors and the first unused
/// imports outside, each by its file and line.
fn seen(stdout: &str, written: &BTreeSet<String>, round: usize, made: usize, code: Option<i32>) -> Vec<String> {
    let (mut errors, mut unused, mut outside) = (Vec::new(), 0, Vec::new());
    for read in compiler_messages(stdout) {
        let message = &read;
        let span = message["spans"].as_array().and_then(|s| s.first());
        let file = span.and_then(|s| s["file_name"].as_str()).unwrap_or("?").replace('\\', "/");
        let at = span.and_then(|s| s["line_start"].as_u64()).unwrap_or(0);
        if message["level"] == "error" {
            errors.push(format!("round {round}\terror\t{file}:{at}\t{}", message["message"].as_str().unwrap_or_default()));
        } else if message["code"]["code"] == "unused_imports" {
            unused += 1;
            if !written.contains(&file) {
                outside.push(format!("round {round}\toutside\t{file}:{at}"));
            }
        }
    }
    let code = code.map_or_else(|| "none".to_string(), |c| c.to_string());
    let counts = format!(
        "round {round}\t{made} fixes, {} errors, {unused} unused imports ({} outside the files written), cargo exit {code}",
        errors.len(),
        outside.len()
    );
    std::iter::once(counts).chain(errors.into_iter().take(5)).chain(outside.into_iter().take(5)).collect()
}

/// A diagnostic child's suggested edits: each span's file, bytes, new text and whether it applies as it is.
fn suggested(child: &Value) -> Vec<(Fix, bool)> {
    let spans = child["spans"].as_array().map(Vec::as_slice).unwrap_or_default();
    spans
        .iter()
        .filter_map(|s| {
            let text = s["suggested_replacement"].as_str()?.to_string();
            let file = s["file_name"].as_str()?.replace('\\', "/");
            let (start, end) = (s["byte_start"].as_u64()? as usize, s["byte_end"].as_u64()? as usize);
            Some(((file, start, end, text), s["suggestion_applicability"] == "MachineApplicable"))
        })
        .collect()
}

/// The imports cargo's JSON output `stdout` names for what its errors miss, in the files `written`: each missing name's
/// where its candidates are one.
fn missing(stdout: &str, written: &BTreeSet<String>) -> BTreeSet<Fix> {
    let mut out = BTreeSet::new();
    for message in compiler_messages(stdout) {
        let children = message["children"].as_array().map(Vec::as_slice).unwrap_or_default();
        if message["level"] == "error" {
            for child in children {
                let said = child["message"].as_str().unwrap_or_default();
                if !(said.starts_with("consider importing") || said.contains("perhaps you want to import it")) {
                    continue;
                }
                let edits: Vec<Fix> = suggested(child).into_iter().map(|(f, _)| f).collect();
                let candidates: BTreeSet<&str> = edits.iter().map(|(.., text)| text.as_str()).collect();
                if candidates.len() == 1 {
                    out.extend(edits.into_iter().filter(|(file, ..)| written.contains(file)));
                }
            }
        }
    }
    out
}

/// The features turning on the test helpers of the workspace's crates, each `<crate>/<feature>`, from cargo's metadata.
fn helpers_of(metadata: &str) -> Vec<String> {
    let read: Value = serde_json::from_str(metadata).unwrap_or_default();
    let packages = read["packages"].as_array().cloned().unwrap_or_default();
    let with = packages.iter().filter(|p| p["features"].get(TEST_UTILS).is_some()).filter_map(|p| p["name"].as_str());
    with.map(|n| format!("{n}/{TEST_UTILS}")).collect()
}

/// `fixes` made in their files, each file's from its end so the bytes before stay where they are; one overlapping a
/// fix made already waits for the next round. A removal leaving its line blank (the compiler's span is the use alone,
/// its indent before it) takes the line. An import added where a line's indent ends (the compiler's text is the
/// `use` and a line break) gives that indent to the line it pushes down.
fn apply(root: &Path, fixes: &BTreeSet<Fix>, said: &mut Vec<String>) -> Result<(), String> {
    let mut by_file: BTreeMap<&str, Vec<&Fix>> = BTreeMap::new();
    for f in fixes {
        by_file.entry(f.0.as_str()).or_default().push(f);
    }
    for (file, mut list) in by_file {
        let path = root.join(file);
        let mut text = std::fs::read_to_string(&path).map_err(|e| format!("{file}: {e}"))?;
        list.sort_by_key(|(_, start, end, _)| std::cmp::Reverse((*start, *end)));
        let mut floor = usize::MAX;
        for (_, start, end, new) in list {
            if *end > floor || *end > text.len() || !text.is_char_boundary(*start) || !text.is_char_boundary(*end) {
                continue;
            }
            let old = text[*start..*end].trim_end().to_string();
            let line = text[..*start].rfind('\n').map_or(0, |i| i + 1);
            let indent = &text[line..*start];
            let new = if start == end && new.ends_with('\n') && !indent.is_empty() && indent.trim().is_empty() {
                format!("{new}{indent}")
            } else {
                new.clone()
            };
            text.replace_range(*start..*end, &new);
            floor = *start;
            if new.is_empty() {
                let from = text[..*start].rfind('\n').map_or(0, |i| i + 1);
                let to = text[*start..].find('\n').map_or(text.len(), |i| *start + i + 1);
                if text[from..to].trim().is_empty() && from < *start {
                    text.replace_range(from..to, "");
                    floor = from;
                }
            }
            said.push(if new.is_empty() { format!("{file}\tdropped\t{old}") } else { format!("{file}\tadded\t{}", new.trim_end()) });
        }
        std::fs::write(&path, text).map_err(|e| format!("{file}: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(code: &str, level: &str, children: &str) -> String {
        format!(
            r#"{{"reason":"compiler-message","message":{{"code":{{"code":"{code}"}},"level":"{level}","children":[{children}]}}}}"#
        )
    }

    fn child(said: &str, spans: &[(&str, usize, usize, &str, &str)]) -> String {
        let spans: Vec<String> = spans
            .iter()
            .map(|(f, s, e, t, a)| {
                format!(r#"{{"file_name":"{f}","byte_start":{s},"byte_end":{e},"suggested_replacement":"{t}","suggestion_applicability":"{a}"}}"#)
            })
            .collect();
        format!(r#"{{"message":"{said}","spans":[{}]}}"#, spans.join(","))
    }

    #[test]
    fn an_import_is_added_only_where_the_compiler_names_one_candidate() {
        let written: BTreeSet<String> = ["crates/b/src/lib.rs".to_string()].into();
        let one = message("E0412", "error", &child("consider importing this struct", &[("crates/b/src/lib.rs", 0, 0, "use x::A;\\n", "MaybeIncorrect")]));
        let two = message(
            "E0412",
            "error",
            &child(
                "consider importing one of these items",
                &[("crates/b/src/lib.rs", 0, 0, "use x::B;\\n", "MaybeIncorrect"), ("crates/b/src/lib.rs", 0, 0, "use y::B;\\n", "MaybeIncorrect")],
            ),
        );
        let elsewhere = message("E0412", "error", &child("consider importing this struct", &[("crates/a/src/lib.rs", 0, 0, "use x::C;\\n", "MaybeIncorrect")]));
        let got = missing(&[one, two, elsewhere].join("\n"), &written);
        let want: BTreeSet<Fix> = [("crates/b/src/lib.rs".to_string(), 0, 0, "use x::A;\n".to_string())].into();
        assert_eq!(got, want, "one candidate, in a file the move wrote");
    }

    #[test]
    fn a_denied_warning_in_a_file_the_move_wrote_is_read() {
        let written: BTreeSet<String> = ["crates/b/src/lib.rs".to_string()].into();
        let warning = |code: &str, file: &str| {
            format!(
                r#"{{"reason":"compiler-message","message":{{"code":{{"code":"{code}"}},"level":"warning","spans":[{{"file_name":"{file}","line_start":7,"is_primary":true}}],"children":[]}}}}"#
            )
        };
        let read = [warning("unreachable_patterns", "crates/b/src/lib.rs"), warning("unreachable_patterns", "crates/a/src/lib.rs"), warning("dead_code", "crates/b/src/lib.rs")];
        let want = vec!["crates/b/src/lib.rs:7\tunreachable_patterns".to_string()];
        assert_eq!(denied(&read.join("\n"), &written), want, "a denied lint, in a file the move wrote");
    }

    #[test]
    fn a_check_failing_with_no_compiler_error_is_unexplained() {
        let error = message("E0425", "error", "");
        assert!(unexplained("", false), "failed, nothing read");
        assert!(!unexplained(&error, false), "a compiler error says why");
        assert!(!unexplained("", true), "it passed");
    }

    #[test]
    fn the_helpers_of_every_crate_that_has_them_are_turned_on() {
        let metadata = r#"{"packages":[{"name":"a","features":{"test-utils":["dep:x"],"ts":[]}},{"name":"b","features":{}},{"name":"c","features":{"test-utils":[]}}]}"#;
        assert_eq!(helpers_of(metadata), ["a/test-utils", "c/test-utils"]);
        assert!(helpers_of("not read").is_empty());
    }
}
