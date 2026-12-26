//! A file's or an inline module's inner attributes (`#![..]`) and inner docs (`//!`, `/*! */`), which Rust wants before
//! any item, a `use` among them: where a line written first goes ([`after_inner`]), and what of a file's stays behind
//! when it lands in another crate ([`allowed_dead_code`]).

use ra_ap_syntax::ast::HasAttrs;
use ra_ap_syntax::{AstNode, Edition, NodeOrToken, SourceFile, SyntaxKind, SyntaxNode, ast};

use crate::cut::line_end;

/// The byte a line written first in `node` (a file, or an inline module's item list) goes at: the start of the line
/// after its last inner attribute or inner doc, where it has one past `from`; else `from`.
pub fn after_inner(node: &SyntaxNode, text: &str, from: usize) -> usize {
    let mut end = None;
    for child in node.children_with_tokens() {
        match &child {
            NodeOrToken::Node(n) if ast::Item::can_cast(n.kind()) => break,
            NodeOrToken::Node(n) if ast::Attr::cast(n.clone()).is_some_and(|a| a.excl_token().is_some()) => end = Some(n.text_range().end()),
            // An inner doc: a doc comment node holding one (`//!`, `/*!`), or such a comment as a token.
            NodeOrToken::Node(n) if n.first_token().is_some_and(|t| t.kind() == SyntaxKind::INNER_DOC_COMMENT) => end = Some(n.text_range().end()),
            NodeOrToken::Token(t) if t.kind() == SyntaxKind::INNER_DOC_COMMENT || (t.kind() == SyntaxKind::COMMENT && (t.text().starts_with("//!") || t.text().starts_with("/*!"))) => {
                end = Some(t.text_range().end());
            }
            _ => {}
        }
    }
    end.map_or(from, |e| line_end(text, usize::from(e)).max(from))
}

/// The bytes of `text` by which its own `#![allow(..)]`s allow dead code: `dead_code` out of a list naming more, else
/// the whole line, its reason with it. They stay behind when the file, or a piece of it, lands in another crate, so that
/// crate's compile says what is dead there; any other lint goes along.
pub fn allowed_dead_code(text: &str) -> Vec<(usize, usize)> {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let mut out = Vec::new();
    for attr in file.attrs().filter(|a| a.excl_token().is_some()) {
        let Some((_, list)) = attr.as_simple_call().filter(|(name, _)| name == "allow") else { continue };
        let entries = entries(&list);
        let Some(n) = entries.iter().position(|&(s, e)| &text[s..e] == "dead_code") else { continue };
        // A `reason = ".."` allows nothing by itself.
        let lints = entries.iter().filter(|&&(s, e)| !text[s..e].starts_with("reason")).count();
        if lints > 1 {
            let (s, e) = entries[n];
            out.push(entries.get(n + 1).map_or_else(|| (entries[n - 1].1, e), |next| (s, next.0)));
            continue;
        }
        let range = attr.syntax().text_range();
        let start = text[..usize::from(range.start())].rfind('\n').map_or(0, |i| i + 1);
        let mut end = line_end(text, usize::from(range.end()));
        // Standing apart between blank lines, it takes one with it.
        if (start == 0 || text[..start].ends_with("\n\n")) && text[end..].starts_with('\n') {
            end += 1;
        }
        out.push((start, end));
    }
    out
}

/// What stands between the commas of an attribute's parentheses, each less the spaces around it: its bytes.
fn entries(list: &ast::TokenTree) -> Vec<(usize, usize)> {
    let mut out: Vec<Option<(usize, usize)>> = vec![None];
    for part in list.syntax().children_with_tokens() {
        match part.kind() {
            SyntaxKind::L_PAREN | SyntaxKind::R_PAREN | SyntaxKind::WHITESPACE | SyntaxKind::COMMENT => {}
            SyntaxKind::COMMA => out.push(None),
            _ => {
                let (s, e) = (usize::from(part.text_range().start()), usize::from(part.text_range().end()));
                if let Some(last) = out.last_mut() {
                    *last = Some((last.map_or(s, |(from, _)| from), e));
                }
            }
        }
    }
    out.into_iter().flatten().collect()
}

/// `held`, spans of a text in order, less `left`.
pub fn less(held: Vec<(usize, usize)>, left: &[(usize, usize)]) -> Vec<(usize, usize)> {
    left.iter().fold(held, |held, &(s, e)| {
        held.into_iter().flat_map(|(a, b)| [(a, b.min(s)), (a.max(e), b)]).filter(|(a, b)| a < b).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file_at(text: &str) -> usize {
        after_inner(SourceFile::parse(text, Edition::Edition2024).tree().syntax(), text, 0)
    }

    fn module_at(text: &str) -> usize {
        let file = SourceFile::parse(text, Edition::Edition2024).tree();
        let list = file.syntax().descendants().find_map(ast::ItemList::cast).unwrap();
        let open = line_end(text, usize::from(list.syntax().text_range().start()));
        after_inner(list.syntax(), text, open)
    }

    #[test]
    fn a_file_writes_below_its_docs_and_inner_attributes() {
        let text = "//! Docs.\n#![allow(dead_code)]\n\nfn f() {}\n";
        assert_eq!(&text[file_at(text)..], "\nfn f() {}\n");
        assert_eq!(file_at("fn f() {}\n"), 0, "none: its start");
        let docs = "//! Docs.\n//! More.\nuse a::B;\n";
        assert_eq!(&docs[file_at(docs)..], "use a::B;\n", "docs alone, parsed into the first item");
    }

    #[test]
    fn a_module_writes_below_its_inner_attributes_past_a_comment() {
        let text = "mod m {\n    // Why.\n    #![allow(dead_code)]\n\n    fn f() {}\n}\n";
        assert_eq!(&text[module_at(text)..], "\n    fn f() {}\n}\n");
        let plain = "mod m {\n    fn f() {}\n}\n";
        assert_eq!(&plain[module_at(plain)..], "    fn f() {}\n}\n", "none: after the brace's line");
    }

    /// `text` as it lands in another crate.
    fn landed(text: &str) -> String {
        less(vec![(0, text.len())], &allowed_dead_code(text)).iter().map(|&(s, e)| &text[s..e]).collect()
    }

    #[test]
    fn allowed_dead_code_stays_behind_line_and_reason() {
        assert_eq!(landed("//! Docs.\n#![allow(dead_code)] // why\n\nfn f() {}\n"), "//! Docs.\n\nfn f() {}\n");
        assert_eq!(landed("//! Docs.\n\n#![allow(dead_code, reason = \"later\")]\n\nfn f() {}\n"), "//! Docs.\n\nfn f() {}\n", "one blank line stays");
        assert_eq!(landed("#![allow(dead_code)]\n\nfn f() {}\n"), "fn f() {}\n", "first in the file");
    }

    #[test]
    fn another_lint_goes_along() {
        assert_eq!(landed("#![allow(dead_code, non_snake_case)] // why\nfn f() {}\n"), "#![allow(non_snake_case)] // why\nfn f() {}\n");
        assert_eq!(landed("#![allow(clippy::all, dead_code)]\nfn f() {}\n"), "#![allow(clippy::all)]\nfn f() {}\n", "the last of its list");
        assert_eq!(landed("#![allow(unused_mut, dead_code, reason = \"later\")]\n"), "#![allow(unused_mut, reason = \"later\")]\n");
        let whole = "#![allow(non_snake_case)]\n#![deny(dead_code)]\nfn f() {}\n";
        assert_eq!(landed(whole), whole, "no allow of dead code");
    }

    #[test]
    fn an_items_own_permission_goes_with_the_item() {
        let own = "#[allow(dead_code)]\nfn f() {}\n\nmod m {\n    #![allow(dead_code)]\n}\n";
        assert_eq!(landed(own), own);
    }

    #[test]
    fn spans_less_others() {
        assert_eq!(less(vec![(0, 10), (12, 20)], &[(3, 5), (12, 14), (18, 25)]), [(0, 3), (5, 10), (14, 18)]);
        assert_eq!(less(vec![(0, 10)], &[(0, 10)]), []);
    }

    #[test]
    fn an_outer_attribute_is_not_inner() {
        let text = "#[cfg(test)]\nfn f() {}\n";
        assert_eq!(file_at(text), 0);
    }
}
