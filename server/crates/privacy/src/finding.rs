//! What the checker found: the commit, the place and the rule. Never the name found, so a finding can be printed, logged and
//! kept in a gate note without carrying the name out again.

use std::fmt;

/// The rule a finding broke.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rule {
    /// A line of the name list matched, by its line number in the list (the list's own words stay in the list).
    Name { list_line: usize },
    /// An author or committer who is none of the mailmap's identities.
    Identity,
    /// A subject longer than [`crate::shape::SUBJECT_MAX`] characters.
    SubjectLong { chars: usize },
    /// A body with no blank line between it and the subject.
    NoBlankLine,
    /// A commit changing code with no `Red-Test:` trailer and no `No-Red:` reason, so the gate's red step has nothing to run.
    NoRedTest,
    /// A commit changing no file that names tests in `Red-Test:` (a trailer-only commit): they pass before it as after it, so the
    /// gate's red step fails on it. The commit that made them pass names them, put there by a replay before it lands.
    RedTestNoChange,
    /// A Red that no commit on its first-parent line names a test of in its `Red-Test:`, so nothing shows it green after.
    RedNotFollowed,
    /// A commit changing what a person sees that names no release-note fragment and says no `No-Note:` reason.
    NoNote,
    /// A `Fixes:` value that is not `#` and an issue's number.
    FixesForm,
    /// A fix whose `Fixes:` issues are not those of the Red its `Red:` names, or that names no Red; or a Red with `Fixes:` that
    /// no later commit names.
    FixesUnmatched,
    /// A fix that writes no release-note fragment and names none (`No-Note:` excuses no fix).
    FixNoFragment,
    /// The attribution trailers wrong.
    Attribution(Attribution),
}

/// How a commit's two attribution trailers ([`crate::shape::CO_AUTHOR`], [`crate::shape::SESSION`]) are wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attribution {
    /// Neither, on a commit not made by hand.
    Missing,
    /// One of them absent, or either more than once.
    Count,
    /// One of them not in its form.
    Form,
    /// They are not the message's last trailers.
    NotLast,
}

impl Rule {
    /// The rule's id as a finding prints it: `name:3`, `identity`, `subject-long`, `no-blank-line`, `no-red-test`,
    /// `red-test-no-change`, `red-not-followed`, `no-note`, `fixes-form`, `fixes-unmatched`, `fix-no-fragment`, `attribution-missing`, `attribution-count`, `attribution-form`, `attribution-not-last`.
    pub fn id(&self) -> String {
        match self {
            Rule::Name { list_line } => format!("name:{list_line}"),
            Rule::Identity => "identity".into(),
            Rule::SubjectLong { .. } => "subject-long".into(),
            Rule::NoBlankLine => "no-blank-line".into(),
            Rule::NoRedTest => "no-red-test".into(),
            Rule::RedTestNoChange => "red-test-no-change".into(),
            Rule::RedNotFollowed => "red-not-followed".into(),
            Rule::NoNote => "no-note".into(),
            Rule::FixesForm => "fixes-form".into(),
            Rule::FixesUnmatched => "fixes-unmatched".into(),
            Rule::FixNoFragment => "fix-no-fragment".into(),
            Rule::Attribution(a) => format!(
                "attribution-{}",
                match a {
                    Attribution::Missing => "missing",
                    Attribution::Count => "count",
                    Attribution::Form => "form",
                    Attribution::NotLast => "not-last",
                }
            ),
        }
    }
}

/// Where in a commit a finding is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// A line of a file the commit holds.
    File { path: String, line: usize },
    /// A line of the commit's message; line 0 for the message as a whole (its trailers, its pairing).
    Message { line: usize },
    Author,
    Committer,
    /// A field of a binary file's metadata (an image's EXIF or XMP, an audio file's tags, a SQLite fixture's dump).
    Metadata { path: String, field: String },
    /// What a release publishes beyond the repository: an image label, a package's metadata, the release notes.
    Release { what: String },
}

/// One finding: the commit (its id as given), the place and the rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub commit: String,
    pub place: Place,
    pub rule: Rule,
}

impl fmt::Display for Finding {
    /// `<commit> <place>: <rule's id>`; the place as `path:line`, `message:line` (`message` for line 0), `author`,
    /// `committer`, `path [field]` or `release <what>`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", self.commit)?;
        match &self.place {
            Place::File { path, line } => write!(f, "{path}:{line}")?,
            Place::Message { line: 0 } => write!(f, "message")?,
            Place::Message { line } => write!(f, "message:{line}")?,
            Place::Author => write!(f, "author")?,
            Place::Committer => write!(f, "committer")?,
            Place::Metadata { path, field } => write!(f, "{path} [{field}]")?,
            Place::Release { what } => write!(f, "release {what}")?,
        }
        write!(f, ": {}", self.rule.id())
    }
}
