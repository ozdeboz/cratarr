//! A file's changes as byte ranges of its text as read, replaced together; and where its lines start, for the index's
//! positions.

/// One change: bytes `start..end` of the text as read become `text` (an insertion when `start == end`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

/// A file's changes, made at once. Insertions at one place keep the order they were asked in; the same change asked
/// twice is made once; changes that overlap are refused.
#[derive(Clone, Debug, Default)]
pub struct Edits {
    list: Vec<Edit>,
}

impl Edits {
    pub fn replace(&mut self, start: usize, end: usize, text: impl Into<String>) {
        self.list.push(Edit { start, end, text: text.into() });
    }

    pub fn insert(&mut self, at: usize, text: impl Into<String>) {
        self.replace(at, at, text)
    }

    /// A change that writes its bytes whole (an item's own path, written as the move names it): it takes the place of
    /// the changes asked before inside it (a module prefix of the same path), an insertion at either end aside.
    pub fn over(&mut self, start: usize, end: usize, text: impl Into<String>) {
        let at_an_end = |e: &Edit| e.start == e.end && (e.start == start || e.start == end);
        self.list.retain(|e| !(start <= e.start && e.end <= end && (e.start, e.end) != (start, end) && !at_an_end(e)));
        self.replace(start, end, text)
    }

    /// Bytes `start..end` of `text` with the changes inside them made (an insertion at either end left out).
    pub fn within(&self, text: &str, start: usize, end: usize) -> Result<String, String> {
        let inside = |e: &&Edit| start <= e.start && e.end <= end && !(e.start == e.end && (e.start == start || e.start == end));
        let list = self.list.iter().filter(inside).map(|e| Edit { start: e.start - start, end: e.end - start, text: e.text.clone() });
        Edits { list: list.collect() }.apply(&text[start..end])
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The text with every change made.
    pub fn apply(&self, text: &str) -> Result<String, String> {
        let mut order: Vec<usize> = (0..self.list.len()).collect();
        order.sort_by_key(|&i| (self.list[i].start, self.list[i].end, i));
        let mut out = String::with_capacity(text.len());
        let (mut at, mut last) = (0, None::<&Edit>);
        for i in order {
            let e = &self.list[i];
            if last == Some(e) {
                continue;
            }
            if e.start < at || e.start > e.end || e.end > text.len() {
                let said = |e: &Edit| {
                    let was = text.get(e.start..e.end).unwrap_or("");
                    format!("{}..{}, {:?} -> {:?}", e.start, e.end, in_brief(was), in_brief(&e.text))
                };
                let after = last.map(|l| format!("; after {}", said(l))).unwrap_or_default();
                return Err(format!("changes overlap at bytes {}{after}", said(e)));
            }
            out.push_str(&text[at..e.start]);
            out.push_str(&e.text);
            (at, last) = (e.end, Some(e));
        }
        out.push_str(&text[at..]);
        Ok(out)
    }
}

/// A text as a refusal shows it: whole up to 120 characters, else its first and last 60 around an ellipsis.
fn in_brief(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= 120 {
        return text.to_string();
    }
    let (head, tail): (String, String) = (chars[..60].iter().collect(), chars[chars.len() - 60..].iter().collect());
    format!("{head}…{tail}")
}

/// An item's bytes with its line: the indentation before it and the line's end after it, when nothing else is on that
/// line (a declaration, or a use the move takes away).
pub fn with_line(text: &str, start: usize, end: usize) -> (usize, usize) {
    let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let s = if text[line_start..start].trim().is_empty() { line_start } else { start };
    let rest = text[end..].find('\n').map_or(text.len() - end, |i| i + 1);
    let e = if text[end..end + rest].trim().is_empty() { end + rest } else { end };
    (s, e)
}

/// Bytes of files' texts as the move writes them, asked for before any path is read (a trait's declaration copies its
/// method's signature, an accessor its field's type): each a mark in a change's text ([`Copies::mark`]), filled once
/// every file's paths are changed ([`Copies::fill`]), so a copy's paths change as the text it copies does.
#[derive(Debug, Default)]
pub struct Copies {
    asked: Vec<(String, usize, usize)>,
    made: Vec<String>,
}

/// A mark's bounds in a change's text: its copy's number between them.
const MARK: (char, char) = ('\u{E000}', '\u{E001}');

impl Copies {
    /// A mark for bytes `start..end` of file `key`'s text, as the move writes them.
    pub fn mark(&mut self, key: &str, start: usize, end: usize) -> String {
        self.asked.push((key.to_string(), start, end));
        format!("{}{}{}", MARK.0, self.asked.len() - 1, MARK.1)
    }

    /// Each copy made by `written`: a file's key and a range, to those bytes as the move writes them.
    pub fn make(&mut self, written: impl Fn(&str, usize, usize) -> Result<String, String>) -> Result<(), String> {
        self.made = self.asked.iter().map(|(k, s, e)| written(k, *s, *e)).collect::<Result<_, _>>()?;
        Ok(())
    }

    /// `text` with each mark its copy.
    pub fn fill(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find(MARK.0) {
            out.push_str(&rest[..at]);
            let after = &rest[at + MARK.0.len_utf8()..];
            let Some(close) = after.find(MARK.1) else { break };
            let made = after[..close].parse::<usize>().ok().and_then(|n| self.made.get(n));
            out.push_str(made.map_or(&rest[at..at + MARK.0.len_utf8() + close + MARK.1.len_utf8()], String::as_str));
            rest = &after[close + MARK.1.len_utf8()..];
        }
        out.push_str(rest);
        out
    }
}

/// Where each line of a text starts: the index gives a position as a line and a byte column.
pub struct Lines {
    starts: Vec<usize>,
    len: usize,
}

impl Lines {
    pub fn new(text: &str) -> Lines {
        let mut starts = vec![0];
        starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        Lines { starts, len: text.len() }
    }

    /// The line (from 0) a byte offset is on.
    pub fn line_of(&self, at: usize) -> usize {
        self.starts.partition_point(|&s| s <= at) - 1
    }

    /// The byte offset of a line and column, when it is in the text.
    pub fn offset(&self, line: u32, col: u32) -> Option<usize> {
        let at = self.starts.get(line as usize)? + col as usize;
        (at <= self.len).then_some(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_are_made_from_the_text_as_read_in_order() {
        let mut e = Edits::default();
        e.replace(4, 9, "fix_a::serve");
        e.insert(0, "a");
        e.insert(0, "b");
        e.replace(4, 9, "fix_a::serve");
        assert_eq!(e.apply("use super::x;").unwrap(), "abuse fix_a::serve::x;");
    }

    #[test]
    fn a_copy_is_its_bytes_with_the_changes_inside_them() {
        let text = "fn f() -> crate::a::T {}";
        let mut edits = Edits::default();
        edits.replace(10, 18, "fix_b::a");
        edits.insert(0, "pub ");
        let mut copies = Copies::default();
        let mark = copies.mark("k", 0, 21);
        copies.make(|_, s, e| edits.within(text, s, e)).unwrap();
        assert_eq!(copies.fill(&format!("    {mark};")), "    fn f() -> fix_b::a::T;");
    }

    #[test]
    fn overlapping_changes_are_refused() {
        let mut e = Edits::default();
        e.replace(0, 5, "x");
        e.replace(3, 6, "y");
        assert_eq!(e.apply("0123456789"), Err("changes overlap at bytes 3..6, \"345\" -> \"y\"; after 0..5, \"01234\" -> \"x\"".to_string()));
    }

    #[test]
    fn a_change_over_others_takes_the_place_of_those_inside_it() {
        let mut e = Edits::default();
        e.replace(2, 5, "prefix");
        e.insert(0, "y");
        e.insert(2, "at its start");
        e.over(2, 8, "Z");
        assert_eq!(e.apply("0123456789").as_deref(), Ok("y01at its startZ89"));
    }

    #[test]
    fn a_position_is_a_line_and_a_byte_column() {
        let l = Lines::new("ab\n\u{e9}cd\n");
        assert_eq!(l.offset(1, 2), Some(5));
        assert_eq!(l.offset(3, 0), None);
        assert_eq!((l.line_of(0), l.line_of(2), l.line_of(3), l.line_of(8)), (0, 0, 1, 2));
    }

    #[test]
    fn a_declaration_leaves_with_its_line() {
        let text = "//! a.\npub mod foo;\n\nfn x() {}\n";
        assert_eq!(with_line(text, 7, 19), (7, 20));
        let inline = "mod t {\n    mod u;\n}\n";
        assert_eq!(with_line(inline, 12, 18), (8, 19));
    }
}
