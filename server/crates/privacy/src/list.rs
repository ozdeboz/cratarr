//! The name list, in git filter-repo's `--replace-text` format, the one file the history rewrite, the tree check and this
//! checker read: a line `pattern` or `pattern==>replacement`; a pattern plain or `literal:` (the text exactly, case and all)
//! or `regex:`; `#` comments and blank lines skipped. `glob:` is refused, as is a list with no pattern: a list read wrong
//! must stop the check, never pass it (fail closed).

use crate::finding::Rule;

/// Why a list could not be read. A line number only: the list's words never leave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListError {
    /// A `regex:` line that does not compile.
    Regex { line: usize },
    /// A kind of pattern the checker does not read (`glob:`).
    Unsupported { line: usize },
    /// No pattern at all.
    Empty,
}

/// One pattern: the text exactly (plain or `literal:`), or a regex.
#[derive(Debug)]
enum Pattern {
    Literal(String),
    Regex(regex::Regex),
}

impl Pattern {
    fn matches(&self, line: &str) -> bool {
        match self {
            Pattern::Literal(text) => line.contains(text.as_str()),
            Pattern::Regex(re) => re.is_match(line),
        }
    }
}

/// The list's patterns, each with its line in the file.
#[derive(Debug, Default)]
pub struct NameList {
    patterns: Vec<(usize, Pattern)>,
}

impl NameList {
    pub fn parse(text: &str) -> Result<NameList, ListError> {
        let mut patterns = Vec::new();
        for (n, raw) in text.lines().enumerate() {
            let line = n + 1;
            if raw.trim().is_empty() || raw.starts_with('#') {
                continue;
            }
            // The replacement after `==>` is the rewrite's, not the check's.
            let pattern = raw.split_once("==>").map_or(raw, |(p, _)| p);
            let read = if let Some(re) = pattern.strip_prefix("regex:") {
                Pattern::Regex(regex::Regex::new(re).map_err(|_| ListError::Regex { line })?)
            } else if pattern.starts_with("glob:") {
                return Err(ListError::Unsupported { line });
            } else {
                Pattern::Literal(pattern.strip_prefix("literal:").unwrap_or(pattern).to_string())
            };
            patterns.push((line, read));
        }
        if patterns.is_empty() {
            return Err(ListError::Empty);
        }
        Ok(NameList { patterns })
    }

    /// Each (line of `text`, counted from 1, CRLF or LF) a pattern matches, the pattern's rule; once per line and pattern, in
    /// the text's order, then the list's.
    pub fn find(&self, text: &str) -> Vec<(usize, Rule)> {
        let mut found = Vec::new();
        for (n, line) in text.lines().enumerate() {
            for (list_line, pattern) in &self.patterns {
                if pattern.matches(line) {
                    found.push((n + 1, Rule::Name { list_line: *list_line }));
                }
            }
        }
        found
    }
}
