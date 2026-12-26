//! Paths through modules: a path whose module prefix the move touches (it is written in a moved file, or names a module
//! or item that moves) is resolved as it would be after the move; when it would name another module than the one its
//! item is in, the prefix becomes that module's own path from where the path is written.
//!
//! A path's prefix is its leading segments that name modules (`crate`, `self`, `super`, a crate's name, a module's
//! name), each read from the index; its anchor is the segment after them.
//!
//! A use with braces changes as a whole ([`rewrite`]): its leaves' segments span its trees, so no leaf's prefix is a
//! range of its own. A glob of a cut module leads to one piece, the first its scope reads where it reads none of the
//! one written; it takes a glob of each other piece its scope reads ([`globs`]). A use binding a cut module's name
//! leads to the piece the paths through it read, when they read none of the first ([`bindings`]).
//!
//! A re-export (`pub use`, `pub(..) use`) the move would point up or across, its item after the move in another crate
//! that is not on a lower tier, goes: the code-shape tool's rule (`reexport_counts`), which counts it as no edge of the
//! target. A path reading an item through it reads the item where it is ([`going`]). One only tests compile
//! (`#[cfg(test)]`) stays, as any use: tests may read a crate above. Through a renamed one, a path reads the item by
//! its own name, and a use binding the name keeps it (`OPEN as SYNC`). A name read bare where one bound it, in its
//! module or a module whose glob brings the name in, is the item's path written in full ([`bare`]).
//!
//! A use the move leaves read by nothing goes, with its line and the crate it named: every path that read through it is
//! written elsewhere ([`unread`]).
//!
//! A macro call's arguments are tokens to the parser, not paths: its runs of names joined by `::` are read as paths
//! ([`token_paths`]), and the index, which resolves a macro's tokens, says what each names.
//!
//! An attribute's string can hold Rust a derive reads: a type (ts-rs's `as = "..."`) or a function serde calls. Its
//! paths are read where its key says so ([`attr_strings`]); the index reads none of their names, so each is found by
//! name ([`by_name`]), and the path changes as one written in code does.
//!
//! A doctest is a crate of its own: its code ([`doctests`]) names the tree's crates by their names, as their tests
//! do, and the index reads none of it. Each path is found by name from the root of the crate it names ([`by_name`])
//! and written in full where its item goes ([`within`]); the doctest's crate lists that crate for its tests. A use
//! with braces there that would change is refused.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use ra_ap_syntax::{AstNode, Edition, SourceFile, SyntaxKind, SyntaxNode, SyntaxToken, ast};
use scip::types::descriptor::Suffix;

use crate::edit::{Lines, with_line};
use crate::mods::Decl;
use crate::outside::{Gate, Reader};
use crate::syms::{ModPath, Sym};
use crate::tree::{File, Place, Tree};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kw {
    Crate,
    SelfMod,
    Super,
    Name,
    Other,
}

#[derive(Clone, Debug)]
pub struct Seg {
    pub start: usize,
    pub end: usize,
    pub kw: Kw,
    pub name: String,
}

/// A path as written: its segments, where a leading `::` starts, the inline modules it is written in (outermost
/// first), for a leaf of a use with braces, that use and the leaf's tree (in [`Read::uses`]), whether it is a use's
/// leaf binding its last name (no `as`, no `*`; a `self` in braces binds its module's), the name a use's leaf binds in
/// its place ([`alias`]), whether a doctest writes it ([`doctests`]; a leaf's use is then the doctest's), and for a
/// use's leaf written in a block (a function's body), that block's bytes: it binds there alone ([`block_of`]).
#[derive(Clone, Debug)]
pub struct Found {
    pub segs: Vec<Seg>,
    pub lead: Option<usize>,
    pub inline: Vec<String>,
    pub use_leaf: Option<(usize, usize)>,
    pub binds: bool,
    pub alias: Option<String>,
    pub doctest: bool,
    pub block: Option<(usize, usize)>,
}

impl Found {
    /// The name a use's leaf binds: its alias, else its last name when it binds that; none for a glob, `as _`, and any
    /// path not a use's leaf.
    fn bound(&self) -> Option<&String> {
        self.alias.as_ref().or(self.segs.last().filter(|_| self.binds).map(|s| &s.name))
    }
}

/// A use with braces as written: its bytes (its attributes, docs and visibility among them), where its `use` keyword
/// starts, a leading `::`, and its trees, the top one first.
#[derive(Clone, Debug)]
pub struct UseItem {
    pub start: usize,
    pub end: usize,
    pub keyword: usize,
    pub lead: Option<usize>,
    pub trees: Vec<UseNode>,
}

/// One tree of a use with braces.
#[derive(Clone, Debug, Default)]
pub struct UseNode {
    pub start: usize,
    pub end: usize,
    /// Its own path: from its first segment to its last, and their names.
    pub path: Option<(usize, usize, Vec<String>)>,
    /// Its braces, for a tree with them.
    pub list: Option<UseList>,
    /// A leaf's path, in [`Read::found`].
    pub found: Option<usize>,
    /// What a leaf's path is followed by (` as X`, `::*`; `::*` for a lone `*`).
    pub tail: String,
    /// Its path is `self` alone.
    pub is_self: bool,
}

/// A tree's braces: their bytes, the trees in them in order, and whether a comment is written among those.
#[derive(Clone, Debug)]
pub struct UseList {
    pub start: usize,
    pub end: usize,
    pub trees: Vec<usize>,
    pub commented: bool,
}

/// A file's paths, its uses with braces, the byte ranges whose occurrences never reach another crate (visibilities,
/// `pub(crate)`, and the names of `mod` declarations), the bytes of each use at its top level, its inline modules, the
/// paths written in its attributes' strings ([`attr_strings`]), and the leaves of its uses, and of its re-exports
/// among them (`pub use`, `pub(..) use`, as the code-shape tool reads one), each by its index in `found` with its
/// use's bytes; and the paths its doctests write ([`doctests`]).
pub struct Read {
    pub found: Vec<Found>,
    pub uses: Vec<UseItem>,
    pub own: Vec<(usize, usize)>,
    pub top_uses: Vec<(usize, usize)>,
    pub inline: Vec<Inline>,
    pub in_strings: Vec<Found>,
    pub in_uses: Vec<(usize, (usize, usize))>,
    pub reexports: Vec<(usize, (usize, usize))>,
    pub in_doctests: Vec<Found>,
    /// The names a macro call's strings capture (`format!("{HELD}…")`): a read the index may name but no path writes,
    /// so none is rewritten; only a use's leaf binding the name is kept for it ([`captures`]).
    pub in_captures: Vec<Found>,
}

/// An inline module: its path in the file (outermost first), the end of its `{` line, its uses (each one's end and
/// its line's), and the indentation its items take. A use a piece takes there goes after the line the last use it
/// holds ends on, else after the `{` line and the module's inner attributes and docs ([`Inline::after`]).
#[derive(Debug, PartialEq, Eq)]
pub struct Inline {
    pub path: Vec<String>,
    pub open: usize,
    pub uses: Vec<(usize, usize)>,
    pub indent: String,
}

impl Inline {
    /// Where a use a piece takes goes: after the line the last use it holds (`holds`) ends on, else after the `{`
    /// line and the module's inner attributes and docs ([`crate::inner`]). A use it does not hold is in what it leaves
    /// out, as may be the line after it.
    pub fn after(&self, holds: impl Fn(usize) -> bool) -> usize {
        self.uses.iter().filter(|&&(end, _)| holds(end.saturating_sub(1))).map(|&(_, line)| line).max().unwrap_or(self.open)
    }
}

/// An inline module's [`Inline`].
fn inline_of(text: &str, m: &ast::Module, list: &ast::ItemList) -> Option<Inline> {
    let line_end = |e: usize| text[e..].find('\n').map_or(text.len(), |i| e + i + 1);
    let open: usize = list.l_curly_token()?.text_range().end().into();
    use ast::HasModuleItem;
    let uses = list
        .items()
        .filter(|i| matches!(i, ast::Item::Use(_)))
        .map(|u| {
            let end: usize = u.syntax().text_range().end().into();
            (end, line_end(end))
        })
        .collect();
    let first = list.items().next().map(|i| usize::from(i.syntax().text_range().start()));
    let indent = match first {
        Some(s) => text[..s].rsplit('\n').next().unwrap_or_default().to_string(),
        None => {
            let start = usize::from(m.syntax().text_range().start());
            format!("{}    ", text[..start].rsplit('\n').next().unwrap_or_default())
        }
    };
    Some(Inline { path: inline_modules(m.syntax()), open: crate::inner::after_inner(list.syntax(), text, line_end(open)), uses, indent })
}

fn range(node: &SyntaxNode) -> (usize, usize) {
    let r = node.text_range();
    (r.start().into(), r.end().into())
}

/// Whether an inline module around a node defines an item of this name, which a read there of the name reaches before
/// the file's own.
fn defined_inline(node: &SyntaxNode, name: &str) -> bool {
    node.ancestors().filter_map(ast::Module::cast).filter_map(|m| m.item_list()).any(|list| {
        ast::HasModuleItem::items(&list)
            .any(|i| ast::AnyHasName::cast(i.syntax().clone()).and_then(|n| ast::HasName::name(&n)).is_some_and(|n| n.text() == name))
    })
}

/// The inline modules around a node, outermost first.
/// The block a node is written in, within its inline module or file (a function's body, a block inside it): a use
/// written there binds its names in that block alone, never in the module around it.
fn block_of(node: &SyntaxNode) -> Option<(usize, usize)> {
    node.ancestors().take_while(|a| !ast::Module::can_cast(a.kind())).find_map(ast::BlockExpr::cast).map(|b| range(b.syntax()))
}

pub fn inline_modules(node: &SyntaxNode) -> Vec<String> {
    let mut names: Vec<String> = node
        .ancestors()
        .filter_map(ast::Module::cast)
        .filter(|m| m.item_list().is_some())
        .filter_map(|m| ast::HasName::name(&m).map(|n| n.text().to_string()))
        .collect();
    names.reverse();
    names
}

fn path_segs(path: &ast::Path) -> (Vec<Seg>, Option<usize>) {
    let mut segs = Vec::new();
    let mut lead = None;
    for (i, s) in path.segments().enumerate() {
        if i == 0 {
            lead = s.coloncolon_token().map(|t| t.text_range().start().into());
        }
        let kw = match s.kind() {
            Some(ast::PathSegmentKind::Name(_)) => Kw::Name,
            Some(ast::PathSegmentKind::CrateKw) => Kw::Crate,
            Some(ast::PathSegmentKind::SelfKw) => Kw::SelfMod,
            Some(ast::PathSegmentKind::SuperKw) => Kw::Super,
            _ => Kw::Other,
        };
        let (node, name) = match s.name_ref() {
            Some(n) => (n.syntax().clone(), n.text().to_string()),
            None => (s.syntax().clone(), String::new()),
        };
        let (start, end) = range(&node);
        segs.push(Seg { start, end, kw, name });
    }
    (segs, lead)
}

/// Whether a use's leaf binds its path's last name.
fn binds(tree: &ast::UseTree) -> bool {
    tree.rename().is_none() && tree.star_token().is_none()
}

/// The name a use's leaf binds in place of its path's last (`as x`); none with no `as`, and for `as _`.
fn alias(tree: &ast::UseTree) -> Option<String> {
    tree.rename().and_then(|r| ast::HasName::name(&r)).map(|n| n.text().to_string())
}

/// A use's leaf as [`use_leaves`] reads it: its segments, where a leading `::` starts, whether it binds its last name,
/// and the name it binds in its place ([`alias`]).
type Leaf = (Vec<Seg>, Option<usize>, bool, Option<String>);

fn use_leaves(tree: &ast::UseTree, mut segs: Vec<Seg>, mut lead: Option<usize>, out: &mut Vec<Leaf>) {
    if let Some(p) = tree.path() {
        let (more, l) = path_segs(&p);
        if segs.is_empty() {
            lead = lead.or(l);
        }
        segs.extend(more);
    }
    match tree.use_tree_list() {
        Some(list) => {
            for t in list.use_trees() {
                use_leaves(&t, segs.clone(), lead, out);
            }
        }
        None => {
            // `self` in braces names the tree it is in.
            if segs.len() > 1 && segs.last().is_some_and(|s| s.kw == Kw::SelfMod) {
                segs.pop();
            }
            out.push((segs, lead, binds(tree), alias(tree)));
        }
    }
}

/// A use with braces' trees, from `tree` down: the index of `tree`'s own. Each leaf's path joins the found ones.
fn use_trees(
    text: &str,
    tree: &ast::UseTree,
    mut segs: Vec<Seg>,
    at: (usize, &[String]),
    item: &mut UseItem,
    found: &mut Vec<Found>,
) -> usize {
    let (start, end) = range(tree.syntax());
    let me = item.trees.len();
    item.trees.push(UseNode { start, end, ..UseNode::default() });
    if let Some(p) = tree.path() {
        let (more, _) = path_segs(&p);
        let (first, last) = (more.first().map_or(start, |s| s.start), more.last().map_or(start, |s| s.end));
        item.trees[me].is_self = more.len() == 1 && more[0].kw == Kw::SelfMod;
        item.trees[me].path = Some((first, last, more.iter().map(|s| s.name.clone()).collect()));
        segs.extend(more);
    }
    match tree.use_tree_list() {
        Some(list) => {
            let (ls, le) = range(list.syntax());
            let commented = list.syntax().children_with_tokens().any(|t| t.kind() == SyntaxKind::COMMENT);
            let trees = list.use_trees().map(|t| use_trees(text, &t, segs.clone(), at, item, found)).collect();
            item.trees[me].list = Some(UseList { start: ls, end: le, trees, commented });
        }
        None => {
            // `self` in braces names the tree it is in.
            if segs.len() > 1 && segs.last().is_some_and(|s| s.kw == Kw::SelfMod) {
                segs.pop();
            }
            item.trees[me].tail = match tree.path() {
                Some(p) => text[usize::from(p.syntax().text_range().end())..end].to_string(),
                None => format!("::{}", &text[start..end]),
            };
            item.trees[me].found = Some(found.len());
            let (binds, alias) = (binds(tree), alias(tree));
            let use_leaf = Some((at.0, me));
            found.push(Found { segs, lead: item.lead, inline: at.1.to_vec(), use_leaf, binds, alias, doctest: false, block: None });
        }
    }
    me
}

/// A use's leaves; a use with braces also as its trees. A re-export's leaves are noted, with its bytes.
fn read_use(text: &str, u: &ast::Use, read: &mut Read) {
    let Some(top) = u.use_tree() else { return };
    let inline = inline_modules(u.syntax());
    let (start, end) = range(u.syntax());
    let from = read.found.len();
    if top.syntax().descendants().any(|n| n.kind() == SyntaxKind::USE_TREE_LIST) {
        let keyword = u.use_token().map_or(start, |t| t.text_range().start().into());
        let first = top.path().and_then(|p| p.segments().next());
        let lead = first.and_then(|s| s.coloncolon_token()).map(|t| t.text_range().start().into());
        let mut item = UseItem { start, end, keyword, lead, trees: Vec::new() };
        use_trees(text, &top, Vec::new(), (read.uses.len(), &inline), &mut item, &mut read.found);
        read.uses.push(item);
    } else {
        let mut leaves = Vec::new();
        use_leaves(&top, Vec::new(), None, &mut leaves);
        for (segs, lead, binds, alias) in leaves {
            read.found.push(Found { segs, lead, inline: inline.clone(), use_leaf: None, binds, alias, doctest: false, block: None });
        }
    }
    let block = block_of(u.syntax());
    for f in &mut read.found[from..] {
        f.block = block;
    }
    read.in_uses.extend((from..read.found.len()).map(|j| (j, (start, end))));
    // As the code-shape tool reads a re-export: `pub`, alone or with one word (`pub(crate)`), never `pub(in ..)`.
    if ast::HasVisibility::visibility(u).is_some_and(|v| !matches!(v.kind(), ast::VisibilityKind::In(_))) {
        read.reexports.extend((from..read.found.len()).map(|j| (j, (start, end))));
    }
}

/// Every path in a file worth reading: each top path outside a visibility and a use, and each use tree's leaves.
pub fn find(text: &str) -> Read {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let mut read = Read {
        found: Vec::new(),
        uses: Vec::new(),
        own: Vec::new(),
        top_uses: Vec::new(),
        inline: Vec::new(),
        in_strings: Vec::new(),
        in_uses: Vec::new(),
        reexports: Vec::new(),
        in_doctests: Vec::new(),
        in_captures: Vec::new(),
    };
    for node in file.syntax().descendants() {
        if node.kind() == SyntaxKind::VISIBILITY {
            read.own.push(range(&node));
        } else if let Some(m) = ast::Module::cast(node.clone()) {
            match (m.item_list(), ast::HasName::name(&m)) {
                (None, Some(name)) => read.own.push(range(name.syntax())),
                (Some(list), _) => read.inline.extend(inline_of(text, &m, &list)),
                _ => {}
            }
        } else if let Some(u) = ast::Use::cast(node.clone()) {
            if node.parent().is_some_and(|p| p.kind() == SyntaxKind::SOURCE_FILE) {
                read.top_uses.push(range(&node));
            }
            read_use(text, &u, &mut read);
        } else if node.kind() == SyntaxKind::TOKEN_TREE && node.parent().is_some_and(|p| p.kind() == SyntaxKind::MACRO_CALL) {
            token_paths(&node, &mut read);
            captures(&node, &mut read.in_captures);
        } else if node.kind() == SyntaxKind::TOKEN_TREE && node.parent().is_some_and(|p| p.kind() == SyntaxKind::TOKEN_TREE_META) {
            attr_strings(&node, &mut read.in_strings);
        } else if let Some(p) = ast::Path::cast(node.clone()) {
            let inside = |k| node.ancestors().any(|a| a.kind() == k);
            if p.parent_path().is_some() || inside(SyntaxKind::VISIBILITY) || inside(SyntaxKind::USE_TREE) {
                continue;
            }
            let (segs, lead) = path_segs(&p);
            let inline = inline_modules(&node);
            read.found.push(Found { segs, lead, inline, use_leaf: None, binds: false, alias: None, doctest: false, block: None });
        }
    }
    doctests(file.syntax(), text, &mut read.in_doctests);
    read
}

/// The paths in a macro call's tokens: each run of names joined by `::` (two `:` with nothing between them), from a
/// name no `.` (a field or method) or `$` (a macro's variable) comes before, or from a leading `::` no name or `>`
/// comes before (else it goes on a path: `<T as Tr>::f`, `x::<T>::y`). A visibility's module (after `pub(` or
/// `pub(in`) is no path: it is its crate's own, as written, as outside a macro ([`find`]).
fn token_paths(tree: &SyntaxNode, read: &mut Read) {
    let inline = inline_modules(tree);
    let toks: Vec<SyntaxToken> =
        tree.descendants_with_tokens().filter_map(|e| e.into_token()).filter(|t| !t.kind().is_trivia()).collect();
    let kw = |t: &SyntaxToken| match t.kind() {
        SyntaxKind::IDENT => Some(Kw::Name),
        SyntaxKind::CRATE_KW => Some(Kw::Crate),
        SyntaxKind::SELF_KW => Some(Kw::SelfMod),
        SyntaxKind::SUPER_KW => Some(Kw::Super),
        _ => None,
    };
    let sep = |i: usize| {
        toks.get(i).zip(toks.get(i + 1)).is_some_and(|(a, b)| {
            a.kind() == SyntaxKind::COLON && b.kind() == SyntaxKind::COLON && a.text_range().end() == b.text_range().start()
        })
    };
    let seg = |t: &SyntaxToken| {
        let r = t.text_range();
        Seg { start: r.start().into(), end: r.end().into(), kw: kw(t).expect("a name"), name: t.text().to_string() }
    };
    let mut i = 0;
    while i < toks.len() {
        if kw(&toks[i]).is_none() {
            i += 1;
            continue;
        }
        let before = |n: usize| i.checked_sub(n).map(|j| &toks[j]);
        let lead = if i >= 2 && sep(i - 2) {
            let goes_on = before(3).is_some_and(|t| kw(t).is_some() || matches!(t.kind(), SyntaxKind::R_ANGLE | SyntaxKind::SELF_TYPE_KW));
            if goes_on {
                i += 1;
                continue;
            }
            Some(usize::from(toks[i - 2].text_range().start()))
        } else {
            let kind = |n: usize| before(n).map(SyntaxToken::kind);
            let visibility = (kind(1), kind(2)) == (Some(SyntaxKind::L_PAREN), Some(SyntaxKind::PUB_KW))
                || (kind(1), kind(2), kind(3))
                    == (Some(SyntaxKind::IN_KW), Some(SyntaxKind::L_PAREN), Some(SyntaxKind::PUB_KW));
            // A name after one `.` is a field or a method; after `..` (two dots touching: a struct update's, a range's) a
            // path starts.
            let two_dots = before(2).zip(before(1)).is_some_and(|(a, b)| {
                a.kind() == SyntaxKind::DOT && b.kind() == SyntaxKind::DOT && a.text_range().end() == b.text_range().start()
            });
            let after_dot = before(1).is_some_and(|t| t.kind() == SyntaxKind::DOT) && !two_dots;
            if visibility || after_dot || before(1).is_some_and(|t| t.kind() == SyntaxKind::DOLLAR) {
                i += 1;
                continue;
            }
            None
        };
        let mut segs = vec![seg(&toks[i])];
        while sep(i + 1) && toks.get(i + 3).is_some_and(|t| kw(t).is_some()) {
            i += 3;
            segs.push(seg(&toks[i]));
        }
        read.found.push(Found {
            segs,
            lead,
            inline: inline.clone(),
            use_leaf: None,
            binds: false,
            alias: None,
            doctest: false,
            block: None,
        });
        i += 1;
    }
}

/// The keys whose string is Rust: a type ts-rs, serde or schemars reads in it, or a path serde calls.
const RUST_IN_STRINGS: [&str; 11] = [
    "as",
    "from",
    "into",
    "try_from",
    "remote",
    "with",
    "default",
    "serialize_with",
    "deserialize_with",
    "skip_serializing_if",
    "getter",
];

/// A file's format captures (`format!("{HELD}…")`, [`captures`]): each name and where it is. The index names none of
/// them (a capture is a string's bytes), so what reads a name only so is found here.
pub fn format_captures(text: &str) -> Vec<(usize, String)> {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let mut out = Vec::new();
    for node in file.syntax().descendants() {
        if node.kind() == SyntaxKind::TOKEN_TREE && node.parent().is_some_and(|p| p.kind() == SyntaxKind::MACRO_CALL) {
            let mut found = Vec::new();
            captures(&node, &mut found);
            out.extend(found.into_iter().map(|f| (f.segs[0].start, f.segs[0].name.clone())));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The names a macro call's string literals capture ([`crate::cut::format_names`], format's inline arguments): each a
/// one-segment path at the name's bytes. A raw string's bytes are its text's; one with an escape is read too (a capture
/// holds no escape), its offsets found in the token.
fn captures(tree: &SyntaxNode, out: &mut Vec<Found>) {
    for t in tree.descendants_with_tokens().filter_map(|e| e.into_token()).filter(|t| t.kind() == SyntaxKind::STRING) {
        let base = usize::from(t.text_range().start());
        for (at, name) in crate::cut::format_names(t.text()) {
            let start = base + at;
            let seg = Seg { start, end: start + name.len(), kw: Kw::Name, name };
            out.push(Found { segs: vec![seg], lead: None, inline: Vec::new(), use_leaf: None, binds: false, alias: None, doctest: false, block: None });
        }
    }
}

/// The paths an attribute's tokens write in strings: each `key = "..."` whose key says its string is Rust
/// ([`RUST_IN_STRINGS`]), under a `cfg_attr` too.
fn attr_strings(tree: &SyntaxNode, out: &mut Vec<Found>) {
    let inline = inline_modules(tree);
    let toks: Vec<SyntaxToken> =
        tree.descendants_with_tokens().filter_map(|e| e.into_token()).filter(|t| !t.kind().is_trivia()).collect();
    for w in toks.windows(3) {
        if RUST_IN_STRINGS.contains(&w[0].text()) && w[1].kind() == SyntaxKind::EQ && w[2].kind() == SyntaxKind::STRING {
            string_paths(&w[2], &inline, out);
        }
    }
}

/// The paths in a string read as a type (a function's path reads as one too), at their bytes in the file: none in a
/// string with an escape, whose bytes are not its text's, nor in one that does not read.
fn string_paths(token: &SyntaxToken, inline: &[String], out: &mut Vec<Found>) {
    const HEAD: &str = "type T = ";
    let Some(inner) = token.text().strip_prefix('"').and_then(|t| t.strip_suffix('"')).filter(|t| !t.contains('\\'))
    else {
        return;
    };
    let parsed = SourceFile::parse(&format!("{HEAD}{inner};"), Edition::Edition2024);
    if !parsed.errors().is_empty() {
        return;
    }
    let shift = |at: usize| at - HEAD.len() + usize::from(token.text_range().start()) + 1;
    for p in parsed.tree().syntax().descendants().filter_map(ast::Path::cast).filter(|p| p.parent_path().is_none()) {
        let (mut segs, lead) = path_segs(&p);
        for s in &mut segs {
            (s.start, s.end) = (shift(s.start), shift(s.end));
        }
        let inline = inline.to_vec();
        out.push(Found { segs, lead: lead.map(shift), inline, use_leaf: None, binds: false, alias: None, doctest: false, block: None });
    }
}

/// The paths a file's doctests write: each fence of Rust ([`rust_fence`]) in a run of doc comments of one mark (`///`
/// or `//!`, whitespace alone between them), from its opening line to its closing one or the run's end, its code read
/// by [`doctest_code`].
fn doctests(tree: &SyntaxNode, text: &str, out: &mut Vec<Found>) {
    let mut runs: Vec<(&str, Vec<SyntaxToken>)> = Vec::new();
    let mut on = false;
    for t in tree.descendants_with_tokens().filter_map(|e| e.into_token()) {
        if t.kind() == SyntaxKind::WHITESPACE {
            continue;
        }
        let Some(mark) = doc_mark(&t) else {
            on = false;
            continue;
        };
        match runs.last_mut() {
            Some((last, run)) if on && *last == mark => run.push(t),
            _ => runs.push((mark, vec![t])),
        }
        on = true;
    }
    for (_, run) in &runs {
        let mut open: Option<(char, usize, bool, usize)> = None;
        for (i, t) in run.iter().enumerate() {
            let line = t.text()[3..].trim();
            match open {
                None => open = fence(line).map(|(c, n, info)| (c, n, rust_fence(info), i + 1)),
                Some((c, n, rust, from)) if closes(line, c, n) => {
                    if rust {
                        doctest_code(&run[from..i], text, out);
                    }
                    open = None;
                }
                Some(_) => {}
            }
        }
        if let Some((_, _, true, from)) = open {
            doctest_code(&run[from..], text, out);
        }
    }
}

/// A doc comment's mark, by its kind: `///` or `//!` (a block's, `/**` or `/*!`, is none: no fence in one is read).
fn doc_mark(t: &SyntaxToken) -> Option<&'static str> {
    let line = t.text().starts_with("//");
    match t.kind() {
        SyntaxKind::OUTER_DOC_COMMENT if line => Some("///"),
        SyntaxKind::INNER_DOC_COMMENT if line => Some("//!"),
        _ => None,
    }
}

/// A fence's opening line: three or more backticks (none in its info string) or tildes; its mark, how many, and its
/// info string.
fn fence(line: &str) -> Option<(char, usize, &str)> {
    let c = line.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let info = line.trim_start_matches(c);
    let n = line.len() - info.len();
    (n >= 3 && !(c == '`' && info.contains('`'))).then_some((c, n, info.trim()))
}

/// Whether a line closes a fence of `n` marks `c`: as many or more, nothing after them.
fn closes(line: &str, c: char, n: usize) -> bool {
    let rest = line.trim_start_matches(c);
    line.len() - rest.len() >= n && rest.trim().is_empty()
}

/// Whether a fence's info string makes its code Rust, as rustdoc reads it: none does; a word of rustdoc's own keeps it
/// so (`rust`, `compile_fail`, `no_run`, `ignore`, an edition, an error code), another word makes it another
/// language's (`text`) unless `rust` is written or one of rustdoc's before it (`should_panic`, `no_run` and `ignore`
/// count only so).
pub fn rust_fence(info: &str) -> bool {
    let (mut rust, mut other) = (false, false);
    for word in info.split([',', ' ', '\t']).filter(|w| !w.is_empty()) {
        let code = word.len() == 5 && word.starts_with('E') && word[1..].bytes().all(|b| b.is_ascii_digit());
        match word {
            "rust" => rust = true,
            "should_panic" | "no_run" | "ignore" => rust = !other,
            w if w.starts_with("ignore-") => rust = !other,
            "compile_fail" | "test_harness" | "standalone_crate" => rust = rust || !other,
            _ if code => rust = rust || !other,
            w if w.starts_with("edition") => {}
            _ => other = true,
        }
    }
    !other || rust
}

/// A doctest's code, the doc comments `lines` between its fences: their bytes from the first's mark to the last's end,
/// each mark (`///`, `//!`) and each hidden line's `#` (`# `, a `#` alone; the first of `##`) made a space, read as a
/// function's body; each path there is set at its bytes in the file, a doctest's.
fn doctest_code(lines: &[SyntaxToken], text: &str, out: &mut Vec<Found>) {
    const HEAD: &str = "fn main() {\n";
    let (Some(first), Some(last)) = (lines.first(), lines.last()) else { return };
    let (start, end) = (usize::from(first.text_range().start()), usize::from(last.text_range().end()));
    let mut code = text.as_bytes()[start..end].to_vec();
    for t in lines {
        let at = usize::from(t.text_range().start()) - start;
        code[at..at + 3].fill(b' ');
        let rest = &t.text()[3..];
        let line = rest.trim();
        if line.starts_with("##") || line.starts_with("# ") || line == "#" {
            code[at + 3 + rest.len() - rest.trim_start().len()] = b' ';
        }
    }
    let Ok(code) = String::from_utf8(code) else { return };
    let read = find(&format!("{HEAD}{code}\n}}"));
    let shift = |at: usize| at - HEAD.len() + start;
    for mut f in read.found.into_iter().chain(read.in_strings) {
        for s in &mut f.segs {
            (s.start, s.end) = (shift(s.start), shift(s.end));
        }
        f.lead = f.lead.map(shift);
        f.doctest = true;
        out.push(f);
    }
}

/// The leaves under a tree of a use with braces, by their trees.
fn leaves(item: &UseItem, t: usize, out: &mut Vec<usize>) {
    let n = &item.trees[t];
    if n.found.is_some() {
        out.push(t);
    }
    for &c in n.list.iter().flat_map(|l| &l.trees) {
        leaves(item, c, out);
    }
}

/// A tree all of whose leaves leave the use.
fn gone(item: &UseItem, t: usize, split: &BTreeSet<usize>) -> bool {
    let mut under = Vec::new();
    leaves(item, t, &mut under);
    under.iter().all(|l| split.contains(l))
}

/// What a use's leaves ask: the paths read (`found`), the path each leaf that needs another takes (`want`, by its index
/// there), and the leaves taken out of their braces to go nowhere (`dropped`, by their trees).
struct Asked<'a> {
    found: &'a [Found],
    want: &'a HashMap<usize, Vec<String>>,
    dropped: &'a BTreeSet<usize>,
}

/// Where tree `t` (under paths `above`) changes in place: when every leaf under it agrees on what its path becomes,
/// that path becomes it; else each tree in its braces settles alone, and a leaf no tree changes leaves the use. A leaf
/// dropped (in `split` from the start) has no say.
fn settle(
    item: &UseItem,
    t: usize,
    above: &[String],
    asked: &Asked,
    edits: &mut Vec<(usize, usize, String)>,
    split: &mut BTreeSet<usize>,
) {
    let Asked { found, want, dropped } = asked;
    let n = &item.trees[t];
    let mut under = Vec::new();
    leaves(item, t, &mut under);
    under.retain(|l| !dropped.contains(l));
    if under.iter().all(|&l| item.trees[l].found.is_none_or(|f| !want.contains_key(&f))) {
        return;
    }
    if let Some((start, end, path)) = &n.path {
        let below = above.len() + path.len();
        // What this path must become for leaf `l`: its path after the move, less the paths above and below this one.
        let new = |l: usize| -> Option<Vec<String>> {
            let f = item.trees[l].found?;
            let names: Vec<String> = found[f].segs.iter().map(|s| s.name.clone()).collect();
            let rest = names.get(below..)?;
            let after = want.get(&f).unwrap_or(&names);
            let fits = after.len() > above.len() + rest.len() && after.starts_with(above) && after.ends_with(rest);
            fits.then(|| after[above.len()..after.len() - rest.len()].to_vec())
        };
        let mut news = under.iter().map(|&l| new(l));
        if let Some(Some(q)) = news.next()
            && news.all(|x| x.as_ref() == Some(&q))
        {
            if q != *path {
                // A leading `::` names a crate: before `crate` it goes.
                let from = if t == 0 && q[0] == "crate" { item.lead.unwrap_or(*start) } else { *start };
                let mut text = q.join("::");
                // A leaf binding the name this path ends in keeps it: this tree, when a leaf, or a `self` in its braces.
                if let Some(was) = renamed(path, &q) {
                    if n.found.is_some_and(|f| found[f].binds) {
                        text = format!("{text} as {was}");
                    }
                    for &c in n.list.iter().flat_map(|l| &l.trees) {
                        let s = &item.trees[c];
                        if s.is_self && s.found.is_some_and(|f| found[f].binds) {
                            edits.push((s.start, s.end, format!("self as {was}")));
                        }
                    }
                }
                edits.push((from, *end, text));
            }
            return;
        }
    }
    match &n.list {
        Some(l) => {
            let mut deeper = above.to_vec();
            deeper.extend(n.path.iter().flat_map(|(_, _, p)| p.iter().cloned()));
            for &c in &l.trees {
                settle(item, c, &deeper, asked, edits, split);
            }
        }
        None => {
            split.insert(t);
        }
    }
}

/// The name a path ends in, when its new names end in another (a module the rules place elsewhere).
fn renamed<'a>(was: &'a [String], now: &[String]) -> Option<&'a String> {
    let (a, b) = (was.last()?, now.last()?);
    (a != b && !matches!(a.as_str(), "self" | "super" | "crate")).then_some(a)
}

/// Takes the trees whose leaves all leave out of their braces, each run with what separates it from the next tree kept
/// (from the last tree kept, at the end); braces left around one tree go, unless it is `self` or a comment is written
/// in them.
fn lists(item: &UseItem, t: usize, split: &BTreeSet<usize>, edits: &mut Vec<(usize, usize, String)>) {
    let Some(l) = &item.trees[t].list else { return };
    let kept: Vec<usize> = l.trees.iter().copied().filter(|&c| !gone(item, c, split)).collect();
    if !kept.is_empty() && kept.len() < l.trees.len() {
        let one = &item.trees[kept[0]];
        if kept.len() == 1 && !one.is_self && !l.commented {
            edits.push((l.start, one.start, String::new()));
            edits.push((one.end, l.end, String::new()));
        } else {
            let mut i = 0;
            while i < l.trees.len() {
                if !gone(item, l.trees[i], split) {
                    i += 1;
                    continue;
                }
                let mut j = i;
                while j + 1 < l.trees.len() && gone(item, l.trees[j + 1], split) {
                    j += 1;
                }
                // A run at the end follows a kept tree: some tree is kept.
                let (from, to) = match l.trees.get(j + 1) {
                    Some(&next) => (item.trees[l.trees[i]].start, item.trees[next].start),
                    None => (item.trees[l.trees[i - 1]].end, item.trees[l.trees[j]].end),
                };
                edits.push((from, to, String::new()));
                i = j + 1;
            }
        }
    }
    for &c in &kept {
        lists(item, c, split, edits);
    }
}

/// A use with braces' changes, by the path each leaf that needs another takes (`want`, by the leaf's index in
/// `found`; every other leaf stays as written). A tree's path changes in place where every leaf under it agrees on its
/// new text; a leaf no tree can change leaves as a use of its own, written as the use was (attributes, docs,
/// visibility), after the line the use ends on, and is taken out of its braces. When every leaf leaves, the first
/// takes the use's place. The leaves `dropped` (by their trees) are taken out of their braces and go nowhere.
pub fn rewrite(
    text: &str,
    item: &UseItem,
    found: &[Found],
    want: &HashMap<usize, Vec<String>>,
    dropped: &BTreeSet<usize>,
) -> Vec<(usize, usize, String)> {
    let (mut edits, mut split) = (Vec::new(), dropped.clone());
    settle(item, 0, &[], &Asked { found, want, dropped }, &mut edits, &mut split);
    lists(item, 0, &split, &mut edits);
    let head = &text[item.start..item.keyword];
    let mut uses: Vec<String> = split
        .iter()
        .filter(|t| !dropped.contains(t))
        .map(|&t| {
            let n = &item.trees[t];
            let after = n.found.and_then(|f| want.get(&f));
            let path = after.map(|p| p.join("::")).unwrap_or_default();
            // A leaf binding its last name keeps it (a `self` binds its module's).
            let keep = n.found.filter(|&f| found[f].binds).and_then(|f| {
                let was: Vec<String> = found[f].segs.iter().map(|s| s.name.clone()).collect();
                renamed(&was, after?).cloned()
            });
            match keep {
                Some(was) => format!("{head}use {path} as {was};"),
                None => format!("{head}use {path}{};", n.tail),
            }
        })
        .collect();
    if !uses.is_empty() && gone(item, 0, &split) {
        edits.push((item.start, item.end, uses.remove(0)));
    }
    if !uses.is_empty() {
        let line = text[..item.start].rfind('\n').map_or(0, |i| i + 1);
        let before = &text[line..item.start];
        let indent = if before.trim().is_empty() { before } else { "" };
        let at = text[item.end..].find('\n').map_or(text.len(), |i| item.end + i);
        edits.push((at, at, uses.iter().map(|u| format!("\n{indent}{u}")).collect()));
    }
    edits
}

/// A path's module prefix the move touches: its bytes, the module it names after the move, the text it becomes when
/// as written it would name another, how many segments it is, whether it is a leaf's of a use with braces (whose
/// change is the use's, see [`UseAfter`]), when it reads an item through a renamed re-export the move takes away, the
/// name after it: its bytes and the item's own name (`OPEN as SYNC` in a use binding the name, outside braces), and
/// whether a doctest writes it (its crate's tests read it, from outside the crate).
#[derive(Clone, Debug)]
pub struct Prefix {
    pub start: usize,
    pub end: usize,
    pub to: Place,
    pub text: Option<String>,
    pub k: usize,
    pub in_use: bool,
    pub anchor: Option<(usize, usize, String)>,
    pub doctest: bool,
}

impl Prefix {
    /// A use the move writes at `at`, naming `to`: no byte of the file's changes.
    pub fn inserted(at: usize, to: Place) -> Prefix {
        Prefix { start: at, end: at, to, text: None, k: 0, in_use: false, anchor: None, doctest: false }
    }

    /// A path whose first name, `first`, is written anew as `full`, the item in `to` it reads.
    fn in_full(first: &Seg, to: Place, full: String) -> Prefix {
        let (start, end) = (first.start, first.end);
        Prefix { start, end: start, to, text: None, k: 0, in_use: false, anchor: Some((start, end, full)), doctest: false }
    }
}

/// A use with braces a touched path is in: its bytes, its changes, and the crates its leaves name after the move (the
/// manifests read these in place of its occurrences, as a leaf's prefix may span another's names).
#[derive(Clone, Debug)]
pub struct UseAfter {
    pub start: usize,
    pub end: usize,
    pub edits: Vec<(usize, usize, String)>,
    pub names: BTreeSet<usize>,
}

/// A file's occurrences by their span, each its symbol ([`occurrences_at`]).
pub type Occurrences = HashMap<(usize, usize), u32>;

/// A file's occurrences by their byte ranges (the first symbol, when several share one).
pub fn occurrences_at(tree: &Tree, file: &File) -> Occurrences {
    let lines = Lines::new(&file.text);
    let mut at = HashMap::new();
    for o in tree.index.files.get(&file.path).into_iter().flatten() {
        if let (Some(s), Some(e)) = (lines.offset(o.line, o.col), lines.offset(o.end_line, o.end_col)) {
            at.entry((s, e)).or_insert(o.sym);
        }
    }
    at
}

/// A file's prefixes the move touches, its uses with braces that hold one, its own ranges (see [`Read`]), the uses a
/// cut file's piece takes of its siblings in other pieces (where they go in, their text), and the siblings it reads in
/// format strings alone (no occurrence of the index names them: [`crate::vis::needed`] widens them all the same).
pub struct Touched {
    pub prefixes: Vec<Prefix>,
    pub uses: Vec<UseAfter>,
    pub own: Vec<(usize, usize)>,
    pub inserts: Vec<(usize, String)>,
    pub formatted: Vec<(u32, usize)>,
}

/// Where a path is in its file, for the piece holding it: a use's leaf by its own tree (its path's first names are its
/// use's); a doctest's by its first name (its use is the doctest's).
fn leaf_at(read: &Read, f: &Found) -> usize {
    match f.use_leaf {
        Some((u, t)) if !f.doctest => read.uses[u].trees[t].start,
        _ => f.lead.or(f.segs.first().map(|s| s.start)).unwrap_or(0),
    }
}

/// A name in a module: the module, and the name.
pub type Named = (ModPath, String);

/// The re-exports the move takes away ([`going`]), by the module each is written in and the name it binds there: the
/// item each binds, by its module and its own name.
pub type Going = HashMap<Named, Named>;

/// Whether a re-export in crate `using` of an item in crate `item`, both after the move, stays: the item is in that
/// crate or on a lower tier (the code-shape tool's `reexport_counts`, by the spec's tiers; with none, its own crate's).
fn keeps(tree: &Tree, using: usize, item: usize) -> bool {
    let tier = |n: usize| tree.tiers.get(&tree.layout.crates[n].short).copied();
    using == item || matches!((tier(item), tier(using)), (Some(i), Some(u)) if i < u)
}

/// Where a re-export's leaf binds its item (the module it is written in, and the name) and the item (its module and
/// own name), when the move takes it away:
/// its item is after the move in another crate than its file's, one not on a lower tier ([`keeps`]); a renamed one
/// binds its item by the name it gives it. One that binds no item by a name (a glob, a module, an item's member,
/// `as _`) is refused: dropping it is not built yet. One only tests compile (`#[cfg(test)]`, or in a file only they
/// compile) is no library's and stays: its crate's tests may read a crate above (a dev-dependency), and the code-shape
/// tool reads tests as no edges. One a feature compiles (`cfg(any(test, feature = ..))`) is its library's when the
/// feature is on, and is judged as any.
fn goes(
    tree: &Tree,
    reader: &Reader,
    file: &File,
    at: &HashMap<(usize, usize), u32>,
    found: &Found,
) -> Result<Option<(Named, Named)>, String> {
    let (Some(module), Some(last)) = (&file.module, found.segs.last()) else { return Ok(None) };
    if matches!(reader.gate_at(&file.path, last.start), Some((Gate::Tests, _))) {
        return Ok(None);
    }
    let Some((n, sym)) = at.get(&(last.start, last.end)).and_then(|&n| Some((n, tree.index.sym(n)?))) else {
        return Ok(None);
    };
    let krate = match sym.module() {
        Some(m) => tree.place_of(&m).map(|p| p.krate),
        None => tree.crate_after(n),
    };
    let Some(krate) = krate.filter(|&k| !keeps(tree, file.to, k)) else { return Ok(None) };
    let bound = found.bound();
    let (Some(bound), Some(item)) = (bound, sym.item().filter(|(_, name)| *name == last.name)) else {
        let line = file.text[..last.start].matches('\n').count() + 1;
        let path: Vec<&str> = found.segs.iter().map(|s| s.name.as_str()).collect();
        let short = |k: usize| tree.layout.crates[k].short.as_str();
        return Err(format!(
            "{}: line {line}: a re-export of {}, pointing from {} to {} after the move: dropping one that binds no \
             item by a name is not built yet",
            file.path,
            path.join("::"),
            short(file.to),
            short(krate)
        ));
    };
    let path = module.path.iter().chain(&found.inline).cloned().collect();
    Ok(Some(((ModPath { package: module.package.clone(), path }, bound.clone()), item)))
}

/// Each item's re-exports, by its symbol (the module each is written in and the name it binds there), and the modules
/// declared private (`mod name;` with no `pub`): read once, for the paths reaching an item behind a private module.
#[derive(Default)]
pub struct Facades {
    by_item: HashMap<u32, Vec<Named>>,
    private: std::collections::HashSet<ModPath>,
}

/// The files with re-exports, each with what [`find`] reads in it and its occurrences ([`occurrences_at`]).
fn reexporting(tree: &Tree) -> impl Iterator<Item = (&File, Read, Occurrences)> + '_ {
    tree.files
        .values()
        .filter(|f| f.text.contains("pub use") || f.text.contains(") use"))
        .filter_map(|file| {
            let read = find(&file.text);
            (!read.reexports.is_empty()).then(|| (file, read, occurrences_at(tree, file)))
        })
}

/// The tree's re-exports and private modules ([`Facades`]); a cut file's, of the text each piece holds.
pub fn facades(tree: &Tree) -> Facades {
    let mut out = Facades::default();
    for (file, read, at) in reexporting(tree) {
        let Some(module) = &file.module else { continue };
        for &(j, _) in &read.reexports {
            let f = &read.found[j];
            let (Some(last), Some(bound)) = (f.segs.last(), f.bound()) else { continue };
            let Some(&sym) = at.get(&(last.start, last.end)).filter(|_| file.holds(leaf_at(&read, f))) else { continue };
            let path = module.path.iter().chain(&f.inline).cloned().collect();
            out.by_item.entry(sym).or_default().push((ModPath { package: module.package.clone(), path }, bound.clone()));
        }
    }
    out.private = crate::mods::decls(tree).into_iter().filter(|d| d.widen.is_some()).map(|d| d.module).collect();
    out
}

/// The bindings (a module as read, and a name) paths read an item through, each where the item is defined elsewhere:
/// `before` the move, by any path; `after` it, by one written in the module's crate after the move (a path from
/// another crate reads past a private one: [`past`]); and the modules a glob reads from a file landing in their crate,
/// each of whose bindings may be read by a name alone.
#[derive(Default)]
pub struct Through {
    before: HashSet<Named>,
    after: HashSet<Named>,
    globbed: HashSet<ModPath>,
}

impl Through {
    /// Whether a use binding `name` in `module` (as read) was read through by another file's path before the move and
    /// is read through by none after it, nor its module by a glob.
    fn left(&self, module: &ModPath, name: &str) -> bool {
        let key = (module.clone(), name.to_string());
        self.before.contains(&key) && !self.after.contains(&key) && !self.globbed.contains(module)
    }
}

/// The modules each module holds after the move, by their names: a use binding one of those names in a type's
/// namespace, the module's own file's, would clash with the declaration ([`shadowed`]).
pub type Arrivals = HashMap<Place, BTreeSet<String>>;

/// Every library file's module after the move, under its parent ([`Arrivals`]).
pub fn arrivals(tree: &Tree) -> Arrivals {
    let mut out = Arrivals::new();
    for file in tree.files.values().filter(|f| f.lib && !tree.gone.contains(&f.key)) {
        let Some(path) = &file.new_module else { continue };
        let place = Place { krate: file.to, path: path.clone() };
        if let (Some(parent), Some(name)) = (place.parent(), path.last()) {
            out.entry(parent).or_default().insert(name.clone());
        }
    }
    out
}

/// The bindings paths read through, over every file's text its piece holds ([`Through`]).
pub fn through(tree: &Tree) -> Through {
    let mut out = Through::default();
    for file in tree.files.values().filter(|f| !tree.gone.contains(&f.key)) {
        let read = find(&file.text);
        let at = occurrences_at(tree, file);
        for f in read.found.iter().filter(|f| file.holds(leaf_at(&read, f))) {
            let syms: Vec<Option<&Sym>> =
                f.segs.iter().map(|s| at.get(&(s.start, s.end)).and_then(|&n| tree.index.sym(n))).collect();
            let k = syms.iter().take_while(|s| s.and_then(Sym::module).is_some()).count();
            let Some(named) = k.checked_sub(1).and_then(|i| syms[i]).and_then(Sym::module) else { continue };
            let lands = tree.place_of(&named).is_some_and(|p| p.krate == file.to);
            match (f.segs.get(k), syms.get(k).copied().flatten()) {
                (Some(s), Some(sym)) if sym.item().is_some_and(|(home, _)| home != named) => {
                    out.before.insert((named.clone(), s.name.clone()));
                    if lands {
                        out.after.insert((named, s.name.clone()));
                    }
                }
                (None, _) if !f.binds && f.alias.is_none() && lands => {
                    out.globbed.insert(named);
                }
                _ => {}
            }
        }
    }
    out
}

impl Facades {
    /// The item re-exported as `named`, a module's name for it; of several (a type and a function), the first by its symbol.
    fn exported(&self, named: &Named) -> Option<u32> {
        self.by_item.iter().filter(|(_, at)| at.contains(named)).map(|(&sym, _)| sym).min()
    }

    /// Whether `module` binds the item `sym` by `name` in a public re-export of it.
    fn public(&self, sym: u32, module: &ModPath, name: &str) -> bool {
        self.by_item.get(&sym).is_some_and(|v| v.iter().any(|(m, b)| m == module && b == name))
    }

    /// Where code in crate `from` (`None`: outside every library) reads an item (`sym`, named `name` there) that is at
    /// `place` after the move: from another crate, through a re-export of it by that name in a module above its own with
    /// a private module between (its public path, as `pub use self::parts::x::Item`), the nearest the crate's root;
    /// else at `place`. Nothing private is widened for it then.
    pub fn reach(&self, tree: &Tree, sym: u32, name: &str, place: Place, from: Option<usize>) -> Place {
        let Some(home) = tree.index.sym(sym).and_then(Sym::home).filter(|_| from != Some(place.krate)) else { return place };
        let hidden = |m: &ModPath| {
            (m.path.len() + 1..=home.path.len())
                .any(|n| self.private.contains(&ModPath { package: home.package.clone(), path: home.path[..n].to_vec() }))
        };
        self.by_item
            .get(&sym)
            .into_iter()
            .flatten()
            .filter(|(m, b)| b == name && m.package == home.package && m.path.len() < home.path.len())
            .filter(|(m, _)| home.path.starts_with(&m.path) && hidden(m))
            .min_by_key(|(m, _)| m.path.len())
            .and_then(|(m, _)| tree.place_of(m))
            .filter(|p| p.krate == place.krate)
            .unwrap_or(place)
    }
}

/// The re-exports the move takes away, over every file ([`goes`]).
pub fn going(tree: &Tree, reader: &Reader) -> Result<Going, String> {
    let mut out = Going::new();
    for (file, read, at) in reexporting(tree) {
        for &(j, _) in &read.reexports {
            let f = &read.found[j];
            if file.holds(leaf_at(&read, f)) {
                out.extend(goes(tree, reader, file, &at, f)?);
            }
        }
    }
    Ok(out)
}

/// A file's prefixes the move touches: of a cut file's piece, those in the text it holds. A re-export the move takes
/// away leaves ([`goes`]), as does a use it leaves read by nothing ([`unread`]): one without braces with its line, a
/// leaf of one with braces out of them, the use with its line once its last leaf goes; what leaves names nothing. So
/// does a use binding the name of a module the move declares in the file ([`Arrivals`]), each path it read written
/// in full ([`shadowed`]).
pub fn prefixes(
    tree: &Tree,
    file: &File,
    (going, facades, through, arrivals, decls): (&Going, &Facades, &Through, &Arrivals, &[Decl]),
    reader: &Reader,
) -> Result<Touched, String> {
    let at = occurrences_at(tree, file);
    let read = find(&file.text);
    let held = |f: &Found| file.holds(leaf_at(&read, f));
    let reads = glob_reads(tree, file, &at);
    let globs_lead = reads.iter().filter_map(|g| {
        let piece = &tree.files[g.lead.as_ref()?];
        Some((g.last, Place { krate: piece.to, path: piece.new_module.clone()? }))
    });
    let ways = Leads { bound: bindings(tree, &at, &read, &held), globs: globs_lead.collect() };
    let mut gone = BTreeSet::new();
    // A leaf naming an item the plan deletes goes with it ([`crate::deletions`]).
    for &(j, _) in &read.in_uses {
        let f = &read.found[j];
        let sym = f.segs.last().and_then(|s| at.get(&(s.start, s.end)));
        if held(f) && sym.is_some_and(|&sym| crate::deletions::named(tree, sym)) {
            gone.insert(j);
        }
    }
    // A glob of a module a cut file holds inline (`super::testing::*`): where the module is whole in one piece gone to
    // another crate, it goes if its piece reads none of the module's items (census 3: library_ja_tests.rs's staying
    // tests), as naming it there would be a cycle. Where it is parted between pieces, read from a file holding no part
    // of it, it is a glob of each piece's part the file reads, in the glob's place (census 3: library.rs's testing, its
    // helpers gone with served_library's tests).
    let in_use: BTreeSet<usize> = read.in_uses.iter().map(|&(j, _)| j).collect();
    let mut inline_globs: Vec<(usize, String)> = Vec::new();
    let mut inline_prefixes = Vec::new();
    for &(j, (us, _)) in &read.in_uses {
        let f = &read.found[j];
        let Some(m) = f.segs.last().and_then(|s| at.get(&(s.start, s.end))).and_then(|&o| tree.index.sym(o)).and_then(Sym::module) else {
            continue;
        };
        let Some((_, whole)) = tree.inline_piece(&m) else { continue };
        let path = &tree.module_files[&m];
        if f.binds || f.alias.is_some() || !held(f) {
            continue;
        }
        let under = |sym: u32| tree.index.sym(sym).and_then(Sym::home).is_some_and(|h| h.package == m.package && h.path.starts_with(&m.path));
        // What the glob brings in: a path's first name, written outside the uses (a use's leaf reads its own way).
        let mut read_from = BTreeSet::new();
        for (i, g) in read.found.iter().enumerate() {
            let Some(seg) = g.segs.first() else { continue };
            let Some(&sym) = at.get(&(seg.start, seg.end)) else { continue };
            if !in_use.contains(&i) && file.holds(seg.start) && under(sym) {
                read_from.extend(tree.cut_defs.get(&sym));
            }
        }
        if whole {
            let there = tree.place_of(&m).map(|p| p.krate);
            if read_from.is_empty() && there.is_some_and(|to| to != file.to) {
                gone.insert(j);
            }
            continue;
        }
        // A piece of the cut file holding a part of the module reads it by the glob as written; one holding none (census
        // 3: follow.rs's playlists piece, its tests' `use super::testing::*`) reads the parts as another file does.
        let holds_part = || {
            let defs = tree.index.files.get(path).into_iter().flatten().filter(|o| o.def && under(o.sym));
            defs.into_iter().any(|o| tree.cut_defs.get(&o.sym) == Some(&file.key))
        };
        if tree.cuts[path].contains(&file.key) && holds_part() {
            continue;
        }
        let Some(depth) = tree.files[path].module.as_ref().map(|fm| fm.path.len()) else { continue };
        // Written before the glob's line, which goes with it, each with the line's indent.
        let line = file.text[..us].rfind('\n').map_or(0, |n| n + 1);
        let indent = &file.text[line..us];
        if !indent.chars().all(char::is_whitespace) {
            continue;
        }
        let mut text = String::new();
        for k in &read_from {
            let piece = &tree.files[*k];
            let Some(at_piece) = &piece.new_module else { continue };
            let place = Place { krate: piece.to, path: at_piece.iter().chain(&m.path[depth..]).cloned().collect() };
            let module = tree.canonical(&place, file.lib.then_some(file.to));
            text.push_str(&format!("{indent}use {module}::*;\n"));
            inline_prefixes.push(Prefix::inserted(line, place));
        }
        gone.insert(j);
        inline_globs.push((line, text));
    }
    for &(j, _) in &read.reexports {
        if held(&read.found[j]) && !gone.contains(&j) && goes(tree, reader, file, &at, &read.found[j])?.is_some() {
            gone.insert(j);
        }
    }
    // A use no path of its piece reads, of an item the move takes where its file's crate may not name it ([`keeps`]),
    // is read from other files through its module, each written where the item is ([`past`]): it goes; so does one
    // whose readers there all left its crate ([`Through`]). A type's stays: a trait is read by its methods, where no
    // path names it.
    let reexported: BTreeSet<usize> = read.reexports.iter().map(|&(j, _)| j).collect();
    let names = file.new_module.as_ref().and_then(|p| arrivals.get(&Place { krate: file.to, path: p.clone() }));
    let mut clashing: HashMap<String, u32> = HashMap::new();
    for &(j, _) in read.in_uses.iter().filter(|_| file.lib) {
        let f = &read.found[j];
        let Some(&target) = f.segs.last().and_then(|s| at.get(&(s.start, s.end))) else { continue };
        let typed = tree.index.sym(target).is_some_and(|s| matches!(s.descs.last(), Some((_, Suffix::Namespace | Suffix::Type))));
        let Some(name) = f.bound().filter(|n| names.is_some_and(|ns| ns.contains(*n))) else { continue };
        if held(f) && f.inline.is_empty() && typed && !reexported.contains(&j) && !gone.contains(&j) {
            gone.insert(j);
            clashing.insert(name.clone(), target);
        }
    }
    for &(j, _) in &read.in_uses {
        let f = &read.found[j];
        let Some(&target) = f.segs.last().and_then(|s| at.get(&(s.start, s.end))) else { continue };
        let (Some(n), Some(sym)) = (tree.crate_after(target), tree.index.sym(target)) else { continue };
        let a_type = matches!(sym.descs.last(), Some((_, Suffix::Type)));
        let stays = keeps(tree, file.to, n) || tree.crate_before(target) == Some(n);
        let module = file.module.as_ref().map(|m| ModPath { package: m.package.clone(), path: m.path.iter().chain(&f.inline).cloned().collect() });
        let left = module.zip(f.bound()).is_some_and(|(m, name)| through.left(&m, name));
        if gone.contains(&j) || reexported.contains(&j) || !held(f) || a_type || (stays && !left) {
            continue;
        }
        if !read_here(&read, &at, j, target, &|p| file.holds(p)) {
            gone.insert(j);
        }
    }
    let mut decided = read
        .found
        .iter()
        .enumerate()
        .map(|(j, f)| -> Result<Option<Prefix>, String> {
            if !held(f) || gone.contains(&j) {
                return Ok(None);
            }
            let full = |f: &Found| shadowed(tree, file, &at, &read, &clashing, f);
            // A name a module arriving takes reads what its use bound, whatever moved through it.
            if let Some(p) = f.segs.first().filter(|s| clashing.contains_key(&s.name)).and_then(|_| full(f)) {
                return Ok(Some(p));
            }
            Ok(prefix(tree, file, &at, &ways, going, facades, f)?.or_else(|| bare(tree, file, &at, &read, going, f)).or_else(|| full(f)))
        })
        .collect::<Result<Vec<_>, _>>()?;
    // A use read by nothing goes; then one only it read through may be read by nothing too. One files below still read
    // through `crate::` stays for them, written again under their gate ([`read_below`]).
    let mut in_attrs = attr_names(&file.text, &|p| file.holds(p));
    in_attrs.extend(item_patterns(tree, file, &at).into_iter().map(|(_, name, _, _)| name));
    let mut kept_below: BTreeMap<usize, String> = BTreeMap::new();
    loop {
        // A const's or a static's symbol is a term's (`…/HELD.`), a function's a method's (`…/f().`).
        let value = |s: u32| tree.index.names.get(s as usize).is_some_and(|n| n.ends_with('.') && !n.ends_with(")."));
        let more: Vec<usize> = unread(&read, &at, &held, &in_attrs, &gone, &decided, &value).into_iter().filter(|u| !kept_below.contains_key(u)).collect();
        if more.is_empty() {
            break;
        }
        for u in more {
            if let Some(gate) = read_below(tree, decls, file, &read, &at, u) {
                kept_below.insert(u, gate);
                continue;
            }
            gone.insert(u);
            decided[u] = None;
        }
    }
    // A leaf kept for the reads below takes their gate: above its use, the use whole, where nothing else of it remains
    // (its text, crate head and all, kept); else written apart under the gate, beside the leaves that remain.
    let mut below = Vec::new();
    for (&u, gate) in kept_below.iter().filter(|(_, g)| !g.is_empty()) {
        let f = &read.found[u];
        let (start, others) = match f.use_leaf {
            Some((i, _)) => {
                let of_it = |j: &usize| *j != u && read.found[*j].use_leaf.is_some_and(|(x, _)| x == i);
                let remain = (0..read.found.len()).filter(of_it).any(|j| held(&read.found[j]) && !gone.contains(&j) && kept_below.get(&j).is_none_or(|g| g != gate));
                (read.uses[i].start, remain)
            }
            None => (read.in_uses.iter().find(|&&(j, _)| j == u).map_or(0, |&(_, (s, _))| s), false),
        };
        let line = file.text[..start].rfind('\n').map_or(0, |n| n + 1);
        if !others {
            if !below.iter().any(|(l, _)| *l == line) {
                below.push((line, gate.clone()));
            }
            continue;
        }
        let path = f.segs.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join("::");
        let alias = f.alias.as_ref().map(|a| format!(" as {a}")).unwrap_or_default();
        below.push((line, format!("{gate}use {path}{alias};\n")));
        gone.insert(u);
        decided[u] = None;
    }
    // A stem's use only gated code reads keeps its readers' gate ([`gated_uses`]).
    let gated = gated_uses(tree, file, &read, &held, (&gone, &decided), &in_attrs);
    let leaves_line = |start: usize, end: usize| {
        let (s, e) = with_line(&file.text, start, end);
        UseAfter { start, end, edits: vec![(s, e, String::new())], names: BTreeSet::new() }
    };
    let mut uses: Vec<UseAfter> = read
        .in_uses
        .iter()
        .filter(|(j, _)| gone.contains(j) && read.found[*j].use_leaf.is_none())
        .map(|&(_, (start, end))| leaves_line(start, end))
        .collect();
    for (i, item) in read.uses.iter().enumerate().filter(|(_, u)| file.holds(u.start)) {
        let of_it = |j: &usize| read.found[*j].use_leaf.is_some_and(|(u, _)| u == i);
        let leaves: Vec<usize> = (0..read.found.len()).filter(of_it).collect();
        // The leaves a cut file's piece does not need, those of a re-export that goes, and those read by nothing: out
        // of their braces.
        let dropped: BTreeSet<usize> = leaves
            .iter()
            .filter(|&&j| !held(&read.found[j]) || gone.contains(&j))
            .filter_map(|&j| Some(read.found[j].use_leaf?.1))
            .collect();
        if leaves.iter().any(|j| gone.contains(j)) && dropped.len() == leaves.len() {
            uses.push(leaves_line(item.start, item.end));
            continue;
        }
        if dropped.is_empty() && leaves.iter().all(|&j| decided[j].is_none()) {
            continue;
        }
        let (mut want, mut names) = (HashMap::new(), BTreeSet::new());
        for &j in leaves.iter().filter(|&&j| held(&read.found[j]) && !gone.contains(&j)) {
            let segs = &read.found[j].segs;
            // A touched prefix names its module after the move; every other segment, what it names after the move.
            let rest = match &decided[j] {
                Some(p) => {
                    names.insert(p.to.krate);
                    if p.text.is_some() || p.anchor.is_some() {
                        let head: Vec<String> = match &p.text {
                            Some(t) => t.split("::").map(String::from).collect(),
                            None => segs[..p.k].iter().map(|s| s.name.clone()).collect(),
                        };
                        // An item read through a renamed re-export, by its own name ([`prefix`]).
                        let mut rest: Vec<String> = segs[p.k..].iter().map(|s| s.name.clone()).collect();
                        if let (Some((_, _, own)), Some(first)) = (&p.anchor, rest.first_mut()) {
                            first.clone_from(own);
                        }
                        want.insert(j, head.into_iter().chain(rest).collect::<Vec<_>>());
                    }
                    &segs[p.k..]
                }
                None => &segs[..],
            };
            // A cut file's module stands in each crate a piece of it lands in (its definition, in the first piece's):
            // what follows it says which.
            let cut = |o: u32| {
                let module = tree.index.sym(o).and_then(Sym::module);
                module.and_then(|m| tree.module_files.get(&m)).is_some_and(|p| tree.cuts.contains_key(p))
            };
            names.extend(rest.iter().enumerate().filter_map(|(i, s)| {
                let &o = at.get(&(s.start, s.end))?;
                if i + 1 < rest.len() && cut(o) { None } else { tree.crate_after(o) }
            }));
        }
        let edits = rewrite(&file.text, item, &read.found, &want, &dropped);
        uses.push(UseAfter { start: item.start, end: item.end, edits, names });
    }
    let mut prefixes: Vec<Prefix> = decided.into_iter().flatten().collect();
    for f in read.in_strings.iter().filter(|f| held(f)) {
        prefixes.extend(prefix(tree, file, &by_name(tree, file, f, None), &ways, going, facades, f)?);
    }
    // A doctest's, by name too; a leaf of a use with braces there would change with no use of the file's.
    for f in read.in_doctests.iter().filter(|f| held(f)) {
        let none = Leads::default();
        let Some(p) = prefix(tree, file, &by_name(tree, file, f, Some(facades)), &none, going, facades, f)? else { continue };
        if p.in_use && p.text.is_some() {
            let line = file.text[..p.start].matches('\n').count() + 1;
            return Err(format!(
                "{}: line {line}: a doctest's use with braces would name another module; rewriting it is not built yet",
                file.path
            ));
        }
        prefixes.push(p);
    }
    let mut formatted: Vec<(u32, usize)> = reads.iter().flat_map(|g| g.formatted.iter().copied()).collect();
    let mut inserts = siblings(tree, file, &at, &read, facades, &mut prefixes, &mut formatted);
    inserts.extend(globs(tree, file, &reads, &mut prefixes));
    inserts.extend(inline_globs);
    for g in gated {
        gate_use(&mut uses, g, &file.text);
    }
    // A root's leaf kept for the reads below, under their gate: at its line, a crate root's file being copied whole.
    inserts.extend(below);
    prefixes.extend(inline_prefixes);
    Ok(Touched { prefixes, uses, own: read.own, inserts, formatted })
}

/// A use binding a module's name: the module, the inline modules the use is written in, and the name.
type Binding = (ModPath, Vec<String>, String);

/// The uses binding a cut module's name, and the piece each leads to when not the first ([`bindings`]).
type Bound = HashMap<Binding, Option<Place>>;

/// Where the uses of a cut module lead when not to the piece written: those binding its name ([`bindings`]), and the
/// globs reading none of the piece written, each by where its last name starts ([`glob_reads`]).
#[derive(Default)]
struct Leads {
    bound: Bound,
    globs: HashMap<usize, Place>,
}

/// The use a path through `name` (module `m`) written in the inline modules `inline` goes through: the nearest one
/// binding it, there or in a module around it (an inline module's glob of its parent brings the parent's in).
fn binding<'b>(bound: &'b Bound, m: &ModPath, inline: &[String], name: &str) -> Option<&'b Option<Place>> {
    (0..=inline.len()).rev().find_map(|n| bound.get(&(m.clone(), inline[..n].to_vec(), name.to_string())))
}

/// The uses binding a cut module's name, and where each leads: the piece the paths through it read (an item's piece; a
/// path going on to a module below it reads the first), when they read none of the first piece, the module's own place
/// (else the first of them in the cut's order). Each path reading another piece is written in full ([`prefix`]); a use
/// leading to a piece nothing reads through it would be read by nothing, and would name that piece's crate.
fn bindings(tree: &Tree, at: &HashMap<(usize, usize), u32>, read: &Read, held: &dyn Fn(&Found) -> bool) -> Bound {
    let sym_at = |s: &Seg| at.get(&(s.start, s.end)).copied();
    let module_at = |s: &Seg| sym_at(s).and_then(|n| tree.index.sym(n)).and_then(Sym::module);
    let (mut bound, mut cuts) = (Bound::new(), HashMap::new());
    for f in read.found.iter().filter(|f| f.binds && held(f)) {
        let Some(last) = f.segs.last().filter(|s| s.kw == Kw::Name) else { continue };
        let Some(m) = module_at(last) else { continue };
        let Some(keys) = tree.module_files.get(&m).and_then(|p| tree.cuts.get(p)) else { continue };
        bound.insert((m.clone(), f.inline.clone(), last.name.clone()), None);
        cuts.insert(m, keys);
    }
    let mut pieces: HashMap<Binding, BTreeSet<&String>> = HashMap::new();
    for r in read.found.iter().filter(|r| !r.binds && r.use_leaf.is_none() && held(r)) {
        let Some(first) = r.segs.first().filter(|s| s.kw == Kw::Name) else { continue };
        let Some((m, keys)) = module_at(first).and_then(|m| cuts.get_key_value(&m)) else { continue };
        let through = (0..=r.inline.len()).rev().map(|n| (m.clone(), r.inline[..n].to_vec(), first.name.clone()));
        let Some(key) = through.into_iter().find(|key| bound.contains_key(key)) else { continue };
        let item = r.segs.get(1).and_then(sym_at).filter(|&n| tree.index.sym(n).is_some_and(|s| s.module().is_none()));
        let piece = item.and_then(|n| tree.cut_defs.get(&n)).filter(|k| keys.contains(*k));
        pieces.entry(key).or_default().insert(piece.unwrap_or(&keys[0]));
    }
    for (key, seen) in pieces {
        let keys = cuts[&key.0];
        if seen.contains(&keys[0]) {
            continue;
        }
        let Some(piece) = keys.iter().find(|k| seen.contains(k)).and_then(|k| tree.files.get(k)) else { continue };
        if let Some(path) = piece.new_module.clone() {
            bound.insert(key, Some(Place { krate: piece.to, path }));
        }
    }
    bound
}

/// The uses a cut file's piece takes of the siblings (items of the same file) it names by their bare names that another
/// piece holds: one each, written from where the piece lands, where the name is written: at its top level after its
/// last use (else its docs), in an inline module (a tests' module naming them through `use super::*`) after the
/// module's last use it holds (else its `{` line); none where a use the piece holds binds the name there already (a
/// parting module's `use super::Hub`, its path following). Each use's module is a path the piece's code goes through
/// (`prefixes`), for the visibility and manifests the move needs. A sibling a format string reads (`{COLUMNS}`), at
/// the top level or in an inline module, is taken so too, the index seeing no path read it, and noted in `formatted`,
/// with its string's start, for its widening. A sibling behind a private module is taken by its re-export from another
/// crate ([`Facades::reach`]).
fn siblings(
    tree: &Tree,
    file: &File,
    at: &HashMap<(usize, usize), u32>,
    read: &Read,
    facades: &Facades,
    prefixes: &mut Vec<Prefix>,
    formatted: &mut Vec<(u32, usize)>,
) -> Vec<(usize, String)> {
    let Some(head) = file.held.as_ref().and_then(|h| h.first()).map(|&(_, e)| e) else { return Vec::new() };
    let mut named: BTreeMap<Vec<String>, BTreeMap<String, Place>> = BTreeMap::new();
    // Each import's gate: the one all its reads share (none: one read ungated, or two gates differing).
    let root = SourceFile::parse(&file.text, Edition::Edition2024).tree().syntax().clone();
    let mut gates: HashMap<(Vec<String>, String), String> = HashMap::new();
    let mut gated = |inline: &Vec<String>, name: &str, gate: String| {
        let held = gates.entry((inline.clone(), name.to_string())).or_insert_with(|| gate.clone());
        if *held != gate {
            held.clear();
        }
    };
    let sibling = |k: &String| *k != file.key && k.split('#').next() == Some(file.path.as_str());
    // A use the piece holds binds the name in that module already.
    let bound = |inline: &Vec<String>, name: &String| {
        read.found.iter().any(|u| &u.inline == inline && u.bound() == Some(name) && u.segs.first().is_some_and(|s| file.holds(s.start)))
    };
    for f in read.found.iter().filter(|f| f.use_leaf.is_none() && f.lead.is_none()) {
        let Some(first) = f.segs.first().filter(|s| s.kw == Kw::Name && file.holds(s.start)) else { continue };
        // A read another rule writes already (a re-export leaving: [`bare`]'s path in full, its anchor) needs nothing
        // here; a stem's `<stem>::` before that path would read `<stem>::crate::…` (census 5's playing tests). A prefix
        // writing nothing (no text, no anchor: the module a path goes through, noted) leaves the read to this.
        if prefixes.iter().any(|p| p.start == first.start && (p.text.is_some() || p.anchor.is_some())) {
            continue;
        }
        let Some(&sym) = at.get(&(first.start, first.end)) else { continue };
        // A staying inline module of the file, read by its bare name (`busy::two()`), is a sibling too.
        let inline = inline_sibling(tree, file, &root, sym, &first.name);
        // An item of a module alone: a field's name a macro's tokens hold (`Who { admin: true, .. }`) is none.
        if inline.is_none() && tree.index.sym(sym).is_none_or(|s| s.module().is_some() || s.item().is_none()) {
            continue;
        }
        // A source's own item beside its trait's mod.rs, read there bare: `<stem>::item`, as two sources' items may
        // share a name ([`crate::traits`]'s `own_apart`).
        if inline.is_none()
            && let Some(stem) = stem_of(tree, file, sym)
        {
            let to = tree.cut_place(sym).unwrap_or_else(|| Place { krate: file.to, path: Vec::new() });
            prefixes.push(Prefix { start: first.start, end: first.start, to, text: Some(format!("{stem}::")), k: 0, in_use: false, anchor: None, doctest: false });
            continue;
        }
        if bound(&f.inline, &first.name) {
            continue;
        }
        let place = match inline {
            Some(place) => place,
            None => {
                let Some(place) = tree.cut_defs.get(&sym).filter(|k| sibling(k)).and_then(|_| tree.cut_place(sym)) else { continue };
                facades.reach(tree, sym, &first.name, place, Some(file.to))
            }
        };
        if let Some(gate) = gate_lines(&root, first.start) {
            gated(&f.inline, &first.name, gate);
        }
        named.entry(f.inline.clone()).or_default().insert(first.name.clone(), place);
    }
    // The file's own top-level items by name (each piece's), for the names format strings read.
    let module = file.module.as_ref().map(|m| &m.path);
    let defined: HashMap<String, u32> = tree
        .index
        .files
        .get(&file.path)
        .into_iter()
        .flatten()
        .filter(|o| o.def)
        .filter_map(|o| {
            let (m, name) = tree.index.sym(o.sym)?.item()?;
            (Some(&m.path) == module).then_some((name, o.sym))
        })
        .collect();
    let bound_top = |name: &str| read.found.iter().any(|u| u.inline.is_empty() && u.bound().is_some_and(|b| b == name) && u.segs.first().is_some_and(|s| file.holds(s.start)));
    let parsed = SourceFile::parse(&file.text, Edition::Edition2024).tree();
    for t in parsed.syntax().descendants_with_tokens().filter_map(|e| e.into_token()).filter(|t| t.kind() == SyntaxKind::STRING) {
        let begin = usize::from(t.text_range().start());
        let Some(node) = t.parent().filter(|_| file.holds(begin)) else { continue };
        // A string in an inline module (a tests' module, reading the file's items through its glob) takes its import
        // there, unless that module binds the name itself: by a use, or by an item of its own on the way out.
        let inline = inline_modules(&node);
        for (_, name) in crate::cut::format_names(t.text()) {
            let Some(&sym) = defined.get(&name) else { continue };
            let bound_here = if inline.is_empty() { bound_top(&name) } else { bound(&inline, &name) || defined_inline(&node, &name) };
            if !bound_here
                && tree.cut_defs.get(&sym).is_some_and(sibling)
                && let Some(place) = tree.cut_place(sym)
            {
                let place = facades.reach(tree, sym, &name, place, Some(file.to));
                match gate_lines(&root, begin).filter(|_| !inline.is_empty()) {
                    Some(gate) => gated(&inline, &name, gate),
                    None => gated(&inline, &name, String::new()),
                }
                named.entry(inline.clone()).or_default().insert(name, place);
                formatted.push((sym, begin));
            }
        }
    }
    // A sibling an identifier pattern names (`IN => ..`): no path reads it, yet left unimported the pattern binds
    // anything.
    for (inline, name, sym, start) in item_patterns(tree, file, at) {
        let bound = read.found.iter().any(|u| u.inline == inline && u.bound() == Some(&name) && u.segs.first().is_some_and(|s| file.holds(s.start)));
        if !bound
            && tree.cut_defs.get(&sym).is_some_and(sibling)
            && let Some(place) = tree.cut_place(sym)
        {
            let place = facades.reach(tree, sym, &name, place, Some(file.to));
            if let Some(gate) = gate_lines(&root, start) {
                gated(&inline, &name, gate);
            }
            named.entry(inline).or_default().insert(name, place);
        }
    }
    let line_end = |e: usize| file.text[e..].find('\n').map_or(file.text.len(), |i| e + i + 1);
    let mut out = Vec::new();
    for (inline, names) in named {
        let (after, indent) = if inline.is_empty() {
            let last = read.top_uses.iter().filter(|(s, _)| file.holds(*s)).map(|&(_, e)| line_end(e)).max();
            (last.unwrap_or(head), String::new())
        } else {
            let Some(m) = read.inline.iter().find(|m| m.path == inline) else { continue };
            (m.after(|at| file.holds(at)), m.indent.clone())
        };
        let mut text = String::new();
        for (name, place) in names {
            for line in gates.get(&(inline.clone(), name.clone())).into_iter().flat_map(|g| g.lines()) {
                text.push_str(&format!("{indent}{line}\n"));
            }
            text.push_str(&format!("{indent}use {}::{name};\n", tree.canonical(&place, Some(file.to))));
            prefixes.push(Prefix::inserted(after, place));
        }
        out.push((after, text));
    }
    out
}

/// Whether files below `file`'s module in its crate read use leaf `u` (of `read`, `at` its occurrences) through `crate::`
/// (`crate::<module>::<name>`, or `super::<name>` from a module just below) to an item staying in its crate: the gate
/// those reads share, from their modules' declarations down and in their files ([`gate_lines_in`]); empty where one is
/// ungated or two differ; none where nothing below reads it so. A crate root's use serves the modules below it: the
/// move rewriting the root's own reads leaves it read by them (census 6: the server's main.rs `catalogue`, read by its
/// tests' modules as `crate::catalogue::Catalogue`). `decls`, the tree's module declarations, made once for every file.
fn read_below(tree: &Tree, decls: &[Decl], file: &File, read: &Read, at: &Occurrences, u: usize) -> Option<String> {
    let leaf = &read.found[u];
    let (name, own) = (leaf.bound()?, file.module.as_ref()?);
    let target = leaf.segs.last().and_then(|s| at.get(&(s.start, s.end)).copied())?;
    if !leaf.inline.is_empty() {
        return None;
    }
    let cfgs = |text: &str| -> Vec<String> {
        let root = SourceFile::parse(text, Edition::Edition2024).tree();
        let item = root.syntax().children().find_map(ast::Item::cast);
        item.map(|i| ast::HasAttrs::attrs(&i).map(|a| a.syntax().text().to_string()).filter(|a| a.starts_with("#[cfg(")).collect()).unwrap_or_default()
    };
    let mut shared: Option<String> = None;
    let below = |g: &&File| g.key != file.key && !tree.gone.contains(&g.key) && g.lib == file.lib && g.to == g.krate;
    for g in tree.files.values().filter(below).filter(|g| g.text.contains(&format!("{name}::"))) {
        let Some(m) = g.module.as_ref().filter(|m| m.package == own.package && m.path.len() > own.path.len() && m.path.starts_with(&own.path)) else {
            continue;
        };
        let (g_read, g_at) = (find(&g.text), occurrences_at(tree, g));
        let root = SourceFile::parse(&g.text, Edition::Edition2024).tree().syntax().clone();
        for f in g_read.found.iter().filter(|f| f.use_leaf.is_none() && f.segs.first().is_some_and(|s| g.holds(s.start))) {
            let names: Vec<&str> = f.segs.iter().map(|s| s.name.as_str()).collect();
            let n = own.path.len();
            let k = match f.segs[0].kw {
                Kw::Crate if names.len() > n + 2 && names[1..=n].iter().zip(&own.path).all(|(a, b)| a == b) && names[n + 1] == name => n + 1,
                Kw::Super if m.path.len() == n + 1 && names.len() > 2 && names[1] == name => 1,
                _ => continue,
            };
            // Through the use: the name reads what it binds, to an item whose crate stays (else the read is rewritten).
            let stays = f.segs.last().and_then(|s| g_at.get(&(s.start, s.end))).is_some_and(|&s| tree.crate_before(s) == tree.crate_after(s));
            if g_at.get(&(f.segs[k].start, f.segs[k].end)) != Some(&target) || !stays {
                continue;
            }
            let mut lines = Vec::new();
            let mut module = Some(m.clone());
            while let Some(here) = module.filter(|h| h.path.len() > n) {
                if let Some(d) = decls.iter().find(|d| d.module == here) {
                    lines.splice(0..0, cfgs(&d.text));
                }
                module = here.parent();
            }
            lines.extend(gate_lines_in(&root, f.segs[0].start, true).unwrap_or_default().lines().map(String::from));
            let mut seen = HashSet::new();
            lines.retain(|l| seen.insert(l.clone()));
            let gate: String = lines.iter().map(|l| format!("{l}\n")).collect();
            shared = Some(match shared {
                None => gate,
                Some(had) if had == gate => had,
                Some(_) => String::new(),
            });
        }
    }
    shared
}

/// The uses the move leaves read by nothing, by their leaves' indexes in `found`: a leaf binding a name (a re-export's
/// readers are elsewhere) that paths read through before the move and none after, each written elsewhere ([`prefix`],
/// [`bare`]) or gone. A path reads through the use binding its first name nearest to where it is written (its module,
/// or one around it, as an inline module's glob of its parent brings the parent's names in), when that name names what
/// the use binds. One no path read before the move stays (a trait, read by its methods), and so does one a path in an
/// attribute's string may read through, or whose name an attribute the piece holds writes (`in_attrs`: a derive's
/// name, which the index reads as the macro, not as what the use binds). Before the move every path of the file
/// counts, after it those its piece holds (`held`): a leaf only other pieces read leaves this one.
fn unread(
    read: &Read,
    at: &HashMap<(usize, usize), u32>,
    held: &dyn Fn(&Found) -> bool,
    in_attrs: &BTreeSet<String>,
    gone: &BTreeSet<usize>,
    decided: &[Option<Prefix>],
    value: &dyn Fn(u32) -> bool,
) -> Vec<usize> {
    let sym = |s: &Seg| at.get(&(s.start, s.end)).copied();
    let mut by_first: HashMap<&str, Vec<usize>> = HashMap::new();
    for (j, f) in read.found.iter().enumerate() {
        if let Some(s) = f.segs.first() {
            by_first.entry(s.name.as_str()).or_default().push(j);
        }
    }
    let reexported: BTreeSet<usize> = read.reexports.iter().map(|&(j, _)| j).collect();
    let mut out = Vec::new();
    for &(u, _) in &read.in_uses {
        let leaf = &read.found[u];
        let (Some(name), Some(target)) = (leaf.bound(), leaf.segs.last().and_then(sym)) else { continue };
        let in_strings = read.in_strings.iter().any(|f| f.segs.first().is_some_and(|s| s.name == *name));
        // A capture the piece holds reads the name through its nearest use as a path would, where the use binds a
        // value a format string can show, a const or a static (`value`); kept for it, never rewritten (a capture is
        // a name alone). One naming a function, a type or a module is a local of that name (census 3's `{album:02}`).
        let captured = value(target) && read.in_captures.iter().any(|f| f.segs[0].name == *name && held(f));
        if reexported.contains(&u) || gone.contains(&u) || !held(leaf) || in_strings || captured || in_attrs.contains(name) {
            continue;
        }
        let binders: Vec<&Found> = read.found.iter().filter(|f| f.bound() == Some(name)).collect();
        // The use a path reads its first name through: the innermost binding it, a use in a block it is written in
        // before one of its module, a deeper module's before its parent's (census 12: requests' tests reading `On`
        // through the file's use, a test's own body binding it again by its own).
        let reaches = |b: &Found, f: &Found| {
            f.inline.starts_with(&b.inline) && b.block.is_none_or(|(s, e)| f.segs.first().is_some_and(|x| s <= x.start && x.start < e))
        };
        let nearest = |f: &Found| {
            binders.iter().filter(|b| reaches(b, f)).max_by_key(|b| (b.inline.len(), b.block.map_or(0, |(s, _)| s + 1))).map(|b| (&b.inline, b.block))
        };
        let reads: Vec<usize> = by_first
            .get(name.as_str())
            .into_iter()
            .flatten()
            .copied()
            .filter(|&j| {
                let f = &read.found[j];
                j != u && nearest(f).is_some_and(|(inline, block)| *inline == leaf.inline && block == leaf.block)
            })
            .filter(|&j| read.found[j].segs.first().and_then(sym).is_none_or(|s| s == target))
            .collect();
        // A path written elsewhere reads through the use no more: its prefix rewritten (to anything but the name), or
        // its first name ([`bare`]).
        let through = |p: &Prefix| {
            p.k > 0 && p.text.as_deref().is_none_or(|t| t == name || t.starts_with(&format!("{name}::")))
        };
        let elsewhere = |j: usize| {
            !held(&read.found[j]) || gone.contains(&j) || decided[j].as_ref().is_some_and(|p| !through(p))
        };
        if !reads.is_empty() && reads.iter().all(|&j| elsewhere(j)) {
            out.push(u);
        }
    }
    out
}

/// A piece's top-level uses that only gated code reads, each by its start, its first word's end and its readers' gate
/// to write above it ([`gate_use`]): every leaf it keeps is read by paths all under one gate ([`gate_lines_in`] from the top: a tests' module's
/// `cfg(test)`, a testing module's `cfg(any(test, feature = ..))`), none outside it, in a string, a capture or an
/// attribute. What read it outside went elsewhere (a stem's source's methods to the trait's file; a hub's to its home
/// piece, its tests going with the trait, census 6's `On`): the library's build would leave it unread, and the import
/// fixes' check drop it, while the gated build reads it ([`crate::imports`]). One whose readers' gates differ, or
/// holding a gate already, is left as it is; so is a re-export, which other files may read. A whole file's own uses
/// are as its code wrote them, and a piece of tests alone joining its trait's tests carries its uses into its modules
/// there: none of theirs is.
fn gated_uses(
    tree: &Tree,
    file: &File,
    read: &Read,
    held: &dyn Fn(&Found) -> bool,
    (gone, decided): (&BTreeSet<usize>, &[Option<Prefix>]),
    in_attrs: &BTreeSet<String>,
) -> Vec<(usize, usize, String)> {
    // A piece of tests alone joining its trait's tests gives its uses to its modules there ([`crate::traits::tests_named`]).
    if (!tree.stems.contains_key(&file.key) && !tree.cuts.contains_key(&file.path)) || tree.tests_join.contains_key(&file.key) {
        return Vec::new();
    }
    let root = SourceFile::parse(&file.text, Edition::Edition2024).tree().syntax().clone();
    let reexported: BTreeSet<usize> = read.reexports.iter().map(|&(j, _)| j).collect();
    let leaves: BTreeSet<usize> = read.in_uses.iter().map(|&(j, _)| j).collect();
    let mut by_use: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for &(j, bytes) in &read.in_uses {
        by_use.entry(bytes).or_default().push(j);
    }
    let mut out = Vec::new();
    for ((start, end), js) in by_use {
        let kept: Vec<usize> = js.iter().copied().filter(|&j| held(&read.found[j]) && !gone.contains(&j)).collect();
        if kept.is_empty()
            || kept.iter().any(|&j| !read.found[j].inline.is_empty() || reexported.contains(&j))
            || file.text[start..end].contains("#[cfg")
        {
            continue;
        }
        // Each read's gate, folded to the one all share: none where one is ungated or two differ.
        let mut shared: Option<Option<String>> = None;
        for &u in &kept {
            let Some(name) = read.found[u].bound() else { shared = Some(None); break };
            let named = |f: &Found| f.segs.first().is_some_and(|s| s.name == *name);
            if in_attrs.contains(name) || read.in_strings.iter().chain(&read.in_captures).any(|f| named(f) && held(f)) {
                shared = Some(None);
                break;
            }
            // A path in an inline module binding the name again reads that; one rewritten reads no use.
            let rebound = |f: &Found| (1..=f.inline.len()).any(|d| read.found.iter().any(|b| b.bound() == Some(name) && b.inline[..] == f.inline[..d]));
            let reads = (0..read.found.len())
                .filter(|&j| !leaves.contains(&j) && named(&read.found[j]) && held(&read.found[j]) && !gone.contains(&j))
                .filter(|&j| decided[j].as_ref().is_none_or(|p| p.k > 0 && p.text.as_deref().is_none_or(|t| t == name)))
                .filter(|&j| !rebound(&read.found[j]));
            for j in reads {
                let gate = read.found[j].segs.first().and_then(|s| gate_lines_in(&root, s.start, true)).filter(|g| !g.is_empty());
                shared = match shared {
                    None => Some(gate),
                    Some(had) => Some(had.filter(|h| gate.as_ref() == Some(h))),
                };
            }
        }
        if let Some(Some(gate)) = shared {
            let word = start + file.text[start..end].find(char::is_whitespace).unwrap_or(end - start);
            out.push((start, word, gate));
        }
    }
    out
}

/// A use's readers' gate ([`gated_uses`]: its bytes from `start`, its first word's `word` end, and the gate's lines)
/// in the change its use takes ([`UseAfter`]): before the text of a change over its start (the use written whole), and
/// of each use written after its line (a leaf leaving its braces, [`rewrite`]); none where that change takes it away.
/// Else over its first word, not inserted before it: a trait's file copies each use's bytes alone, an insertion at
/// their start left out ([`crate::edit::Edits::within`]).
fn gate_use(uses: &mut Vec<UseAfter>, (start, word, gate): (usize, usize, String), text: &str) {
    let over = (start, word, format!("{gate}{}", &text[start..word]));
    let Some(u) = uses.iter_mut().find(|u| u.start <= start && start < u.end) else {
        uses.push(UseAfter { start, end: word, edits: vec![over], names: BTreeSet::new() });
        return;
    };
    let end = u.end;
    let mut covered = false;
    for (s, e, t) in &mut u.edits {
        if *s <= start && start < *e {
            covered = true;
            if !t.is_empty() {
                *t = format!("{gate}{t}");
            }
        } else if s == e && *s >= end {
            // The uses written after the line, a line each: `\n{indent}use ..`.
            *t = t.split_inclusive('\n').map(|l| if l.trim_start().starts_with("use ") { format!("{gate}{l}") } else { l.to_string() }).collect();
        }
    }
    if !covered {
        u.edits.push(over);
    }
}

/// A path whose first name a use binds that leaves, as a module the move declares in its file takes the name
/// (`clashing`: each name and what its use bound): what it bound, written in full in the name's place. One written in
/// an inline module binding the name again reads that.
fn shadowed(
    tree: &Tree,
    file: &File,
    at: &HashMap<(usize, usize), u32>,
    read: &Read,
    clashing: &HashMap<String, u32>,
    found: &Found,
) -> Option<Prefix> {
    let first = found.segs.first()?;
    if found.binds || found.alias.is_some() || found.use_leaf.is_some() {
        return None;
    }
    let &target = clashing.get(&first.name)?;
    if at.get(&(first.start, first.end)).is_some_and(|&n| n != target) {
        return None;
    }
    let rebound = |d: usize| read.found.iter().any(|f| f.inline[..] == found.inline[..d] && f.bound() == Some(&first.name));
    if (1..=found.inline.len()).any(rebound) {
        return None;
    }
    let sym = tree.index.sym(target)?;
    let from = file.lib.then_some(file.to);
    let (to, full) = match sym.module() {
        Some(m) => {
            // A cut module stands in each crate a piece of it lands in: the item read after it says which.
            let next = found.segs.get(1).and_then(|s| at.get(&(s.start, s.end))).copied();
            let piece = next.filter(|&o| tree.index.sym(o).and_then(Sym::home).as_ref() == Some(&m));
            let to = piece.and_then(|o| tree.cut_place(o)).or_else(|| tree.place_of(&m))?;
            let full = tree.canonical(&to, from);
            (to, full)
        }
        None => {
            let (home, name) = sym.item()?;
            let to = tree.cut_place(target).or_else(|| tree.place_of(&home))?;
            let full = format!("{}::{name}", tree.canonical(&to, from));
            (to, full)
        }
    };
    Some(Prefix::in_full(first, to, full))
}

/// The `cfg` attributes of the items around byte `at` of the text `root` parses, inside its nearest module, outermost
/// first, a line each: an import only reads there written under them, as the build without them reads none. None
/// for a read in an impl's header (`impl Hub {`): a lift takes it away, its members' reads deciding.
fn gate_lines(root: &SyntaxNode, at: usize) -> Option<String> {
    gate_lines_in(root, at, false)
}

/// [`gate_lines`], from the file's top when `whole` (the inline modules' gates among them, for an import written at
/// the top), else inside the nearest module.
fn gate_lines_in(root: &SyntaxNode, at: usize, whole: bool) -> Option<String> {
    let Some(token) = root.token_at_offset(at.try_into().unwrap_or_default()).right_biased() else { return Some(String::new()) };
    let mut lines = Vec::new();
    let mut in_body = false;
    for node in token.parent_ancestors().take_while(|n| whole || n.kind() != SyntaxKind::MODULE) {
        in_body |= node.kind() == SyntaxKind::ASSOC_ITEM_LIST;
        if node.kind() == SyntaxKind::IMPL && !in_body {
            return None;
        }
        let Some(item) = ast::Item::cast(node) else { continue };
        let cfgs = ast::HasAttrs::attrs(&item).map(|a| a.syntax().text().to_string()).filter(|a| a.starts_with("#[cfg("));
        lines.splice(0..0, cfgs.collect::<Vec<_>>());
    }
    Some(lines.iter().map(|l| format!("{l}\n")).collect())
}

/// The stem of the module beside `file`'s new module (a trait's folder's mod.rs) holding item `sym`, a source's own
/// ([`crate::traits`]'s `own_apart`): its last name, when its piece is one of [`Tree::stems`] in that module.
fn stem_of(tree: &Tree, file: &File, sym: u32) -> Option<String> {
    let key = tree.cut_defs.get(&sym).filter(|k| tree.stems.contains_key(*k))?;
    let (own, theirs) = (file.new_module.as_ref()?, tree.files.get(key)?.new_module.as_ref()?);
    (theirs.len() == own.len() + 1 && theirs.starts_with(own) && *key != file.key).then(|| theirs.last().cloned()).flatten()
}

/// A staying module of `file`'s own module, `name` (symbol `sym`), declared in the file (inline, or of its own file:
/// `pub mod out;`, census 6's crates.rs) where the piece does not hold the declaration: the place an import of it is
/// written from, the file's module's after the move (where the home piece keeps it), the module's own place below it.
fn inline_sibling(tree: &Tree, file: &File, root: &SyntaxNode, sym: u32, name: &str) -> Option<Place> {
    let own = file.module.as_ref()?;
    let module = tree.index.sym(sym)?.module()?;
    if module.path.len() != own.path.len() + 1 || !module.path.starts_with(&own.path) || module.path.last()? != name {
        return None;
    }
    let named = |m: &ast::Module| ast::HasName::name(m).is_some_and(|n| n.text() == name);
    let decl = root.children().filter_map(ast::Module::cast).find(named)?;
    if file.holds(decl.syntax().text_range().start().into()) {
        return None;
    }
    let place = tree.place_of(own)?;
    // A module of its own file may move apart from its parent: then it is read where it lands, by other rules. So is
    // one whose file is cut, its items landing by their pieces (census 11: `userdata::moved`'s `follow_songs` beside
    // the trait's file, as `moved::follow_songs` reads it there).
    if decl.item_list().is_none() && tree.module_files.get(&module).is_some_and(|p| tree.cuts.contains_key(p)) {
        return None;
    }
    if decl.item_list().is_none() {
        let lands = tree.place_of(&module)?;
        if lands.krate != place.krate || lands.path.split_last().map(|(_, up)| up) != Some(&place.path[..]) {
            return None;
        }
    }
    Some(place)
}

/// An identifier pattern naming an item ([`item_patterns`]): its inline modules, name, symbol and start.
type Pattern = (Vec<String>, String, u32, usize);

/// The identifier patterns of the text a file holds that name an item, not a binding (a const, a unit struct, a
/// variant: `IN => ..`), as the index reads them: each one's inline modules (outermost first), name, symbol and start.
fn item_patterns(tree: &Tree, file: &File, at: &HashMap<(usize, usize), u32>) -> Vec<Pattern> {
    let parsed = SourceFile::parse(&file.text, Edition::Edition2024).tree();
    let mut out = Vec::new();
    for p in parsed.syntax().descendants().filter_map(ast::IdentPat::cast) {
        let Some(name) = ast::HasName::name(&p) else { continue };
        let r = name.syntax().text_range();
        let (s, e) = (usize::from(r.start()), usize::from(r.end()));
        if p.pat().is_some() || p.ref_token().is_some() || p.mut_token().is_some() || !file.holds(s) {
            continue;
        }
        let Some(&sym) = at.get(&(s, e)) else { continue };
        if tree.index.sym(sym).is_none_or(|y| y.module().is_some() || y.item().is_none()) {
            continue;
        }
        let mut inline: Vec<String> = p.syntax().ancestors().filter_map(ast::Module::cast).filter_map(|m| ast::HasName::name(&m)).map(|n| n.text().to_string()).collect();
        inline.reverse();
        out.push((inline, name.text().to_string(), sym, s));
    }
    out
}

/// The names written in the attributes of a text (a derive's, a macro attribute's), in the bytes `holds` keeps.
fn attr_names(text: &str, holds: &dyn Fn(usize) -> bool) -> BTreeSet<String> {
    let parsed = SourceFile::parse(text, Edition::Edition2024).tree();
    parsed
        .syntax()
        .descendants()
        .filter(|n| n.kind() == SyntaxKind::ATTR)
        .flat_map(|a| a.descendants_with_tokens().filter_map(|e| e.into_token()).collect::<Vec<_>>())
        .filter(|t| t.kind() == SyntaxKind::IDENT && holds(usize::from(t.text_range().start())))
        .map(|t| t.text().to_string())
        .collect()
}

/// A path whose first name is an item a re-export the move takes away binds where the path is written (its module, or
/// a module around it, as an inline module's glob of its parent brings the parent's names in; a use binding the name on
/// the way binds it first): the item where it is, its path written in full in the name's place ([`going`]).
fn bare(
    tree: &Tree,
    file: &File,
    at: &HashMap<(usize, usize), u32>,
    read: &Read,
    going: &Going,
    found: &Found,
) -> Option<Prefix> {
    let (module, first) = (file.module.as_ref()?, found.segs.first()?);
    if found.binds || found.alias.is_some() || found.use_leaf.is_some() {
        return None;
    }
    let n = *at.get(&(first.start, first.end))?;
    let item = tree.index.sym(n).filter(|s| s.module().is_none())?.item()?;
    // What a name binding `bound` here reads: the item where it is, if it is this one.
    let reads = |bound: &Named| {
        if *bound != item {
            return None;
        }
        let to = tree.cut_place(n).or_else(|| tree.place_of(&item.0))?;
        let full = format!("{}::{}", tree.canonical(&to, file.lib.then_some(file.to)), item.1);
        Some(Prefix::in_full(first, to, full))
    };
    for depth in (0..=found.inline.len()).rev() {
        let inline = &found.inline[..depth];
        let path = module.path.iter().chain(inline).cloned().collect();
        let here = ModPath { package: module.package.clone(), path };
        if let Some(bound) = going.get(&(here, first.name.clone())) {
            return reads(bound);
        }
        if read.found.iter().any(|f| f.inline == inline && f.bound() == Some(&first.name)) {
            return None;
        }
        // A glob written here of another module whose re-export the move takes away binds it, below any use naming it
        // (census 6: incoming's tests read `BeatThisRow` through `use cratarr_store::catalogue::*;`, which re-exported
        // it from a part; the compiler offered no import).
        let globbed = read.in_uses.iter().map(|&(j, _)| &read.found[j]).filter(|g| g.inline == inline && !g.binds && g.alias.is_none());
        let bound = globbed.into_iter().find_map(|g| {
            let last = g.segs.last().filter(|s| file.text[s.end..].starts_with("::*") && file.holds(s.start))?;
            let module = tree.index.sym(*at.get(&(last.start, last.end))?)?.module()?;
            // A module of the reading file (a testing module's glob, `super::words_testing::*`) moves with its
            // pieces, its re-exports with it: its own rules read it.
            if tree.module_files.get(&module).is_none_or(|p| *p == file.path) {
                return None;
            }
            going.get(&(module, first.name.clone()))
        });
        if let Some(bound) = bound {
            return reads(bound);
        }
    }
    None
}

fn prefix(
    tree: &Tree,
    file: &File,
    at: &HashMap<(usize, usize), u32>,
    ways: &Leads,
    going: &Going,
    facades: &Facades,
    found: &Found,
) -> Result<Option<Prefix>, String> {
    let syms: Vec<Option<&Sym>> =
        found.segs.iter().map(|s| at.get(&(s.start, s.end)).and_then(|&n| tree.index.sym(n))).collect();
    let mods: Vec<Option<ModPath>> = syms.iter().map(|s| s.and_then(Sym::module)).collect();
    let k = mods.iter().take_while(|m| m.is_some()).count();
    if k == 0 {
        return Ok(None);
    }
    let named = mods[k - 1].clone().expect("a module by k");
    // A piece of tests joining its trait's tests ([`crate::traits::place_tests`]) naming its file's own module, as its
    // `use super::*`, is left as written: the join reads it as the trait's file ([`crate::traits::tests_beside`]), and
    // what it names of its source module is imported as a sibling's.
    if tree.tests_join.contains_key(&file.key) && file.module.as_ref() == Some(&named) && k == found.segs.len() {
        return Ok(None);
    }
    let anchor = syms.get(k).copied().flatten();
    // Where the prefix must lead: the module it names, wherever that is after the move (a whole file's items move with
    // its module); for an item of a cut file, the module its piece is.
    let cut = found.segs.get(k).and_then(|s| at.get(&(s.start, s.end))).and_then(|&a| tree.cut_place(a));
    // A cut file's piece naming the file's own module, or one written in it that it holds (a glob of it, as a tests'
    // module's `super::*` or `super::testing::*`), names its own: each piece is that module where it lands. One it
    // does not hold is where the piece holding it lands.
    let held_module = found.segs.get(k - 1).and_then(|s| at.get(&(s.start, s.end))).is_some_and(|&n| holds_def(tree, file, n));
    let own = match (&file.held, &file.new_module, &file.module) {
        (Some(_), Some(path), Some(was))
            if named.package == was.package
                && named.path.starts_with(&was.path)
                && (named.path.len() == was.path.len() || held_module) =>
        {
            Some(Place { krate: file.to, path: path.iter().chain(&named.path[was.path.len()..]).cloned().collect() })
        }
        _ => None,
    };
    // A use binding a cut module's name leads to the piece the paths through it read ([`bindings`]).
    let leads = if found.binds && k == found.segs.len() {
        ways.bound.get(&(named.clone(), found.inline.clone(), found.segs[k - 1].name.clone())).cloned().flatten()
    } else {
        None
    };
    // A glob reading none of the piece written leads to the first it reads ([`globs`]).
    let globbed = !found.binds && found.alias.is_none() && k == found.segs.len();
    let glob = ways.globs.get(&found.segs[k - 1].start).filter(|_| globbed).cloned();
    // A path reading an item through a re-export the move takes away reads it where it is ([`going`]).
    let through = found.segs.get(k).and_then(|s| going.get(&(named.clone(), s.name.clone())));
    let through = through.is_some_and(|item| anchor.and_then(Sym::item).as_ref() == Some(item));
    // The item a path reads through a re-export or a use, where it lands.
    let item = anchor
        .and_then(Sym::item)
        .filter(|(home, _)| *home != named)
        .and_then(|(home, _)| cut.clone().or_else(|| tree.place_of(&home)));
    let real = item.clone().filter(|_| through);
    let moved = |m: &ModPath| {
        tree.place_of(m) != tree.crate_of_package(&m.package).map(|krate| Place { krate, path: m.path.clone() })
    };
    // An item of a cut file is touched where its piece lands elsewhere than its module: one read through a re-export
    // that stays, its piece staying in its module, keeps its path (a module of re-exports, as the open steps).
    let left = |c: &Place| anchor.and_then(Sym::home).is_some_and(|h| tree.place_of(&h).as_ref() != Some(c));
    let touched = file.to != file.krate
        || mods[..k].iter().flatten().any(moved)
        || anchor.and_then(Sym::home).is_some_and(|h| moved(&h))
        || cut.as_ref().is_some_and(|c| tree.place_of(&named).as_ref() != Some(c) && left(c))
        || leads.is_some()
        || glob.is_some()
        || real.is_some();
    if !touched {
        return Ok(None);
    }
    // One the move touches, through a module landing in another crate than its item, reads it where it is ([`past`]).
    let anchor_at = found.segs.get(k).and_then(|s| at.get(&(s.start, s.end)));
    let public = anchor_at.zip(found.segs.get(k)).is_some_and(|(&a, s)| facades.public(a, &named, &s.name));
    let real = real.or_else(|| past(file.to, tree.place_of(&named).as_ref(), item, public));
    // Through a renamed one, the item by its own name: where the path leads to the item's own place, where it is or
    // its cut file's piece (a re-export staying beside the path, its item cut out below it).
    let own_name = real.as_ref().or(cut.as_ref()).and(anchor).and_then(Sym::item).map(|(_, n)| n).filter(|n| *n != found.segs[k].name);
    let led_to = real.clone().or(cut.clone()).or(glob.clone()).or(own).or(leads.clone());
    let Some(to) = led_to.or_else(|| tree.place_of(&named)) else {
        return Ok(None);
    };
    // An item behind a private module, read from another crate, by its re-export ([`Facades::reach`]).
    let to = match (found.segs.get(k), anchor.and(found.segs.get(k)).and_then(|s| at.get(&(s.start, s.end)))) {
        (Some(s), Some(&a)) if own_name.is_none() && leads.is_none() => facades.reach(tree, a, &s.name, to, within(file, found)),
        _ => to,
    };
    let now = resolve(tree, file, &ways.bound, found, &mods, k);
    let mut text = (now.as_ref() != Some(&to)).then(|| tree.canonical(&to, within(file, found)));
    // A use binding the module's name keeps it where the module takes another (its file placed by the rules).
    if let Some(t) = &mut text
        && found.use_leaf.is_none()
        && found.binds
        && k == found.segs.len()
    {
        let was: Vec<String> = found.segs.iter().map(|s| s.name.clone()).collect();
        let after: Vec<String> = t.split("::").map(String::from).collect();
        if let Some(was) = renamed(&was, &after) {
            *t = format!("{t} as {was}");
        }
    }
    // A leading `::` names a crate: before `crate` it goes.
    let start = match (found.lead, &text) {
        (Some(lead), Some(t)) if t.starts_with("crate") => lead,
        _ => found.segs[0].start,
    };
    // A use binding the name, outside braces, keeps it (one in braces keeps it with its use: [`rewrite`]).
    let renaming = own_name.map(|n| {
        let s = &found.segs[k];
        let binding = found.use_leaf.is_none() && found.binds && k + 1 == found.segs.len();
        (s.start, s.end, if binding { format!("{n} as {}", s.name) } else { n })
    });
    let (in_use, doctest) = (found.use_leaf.is_some(), found.doctest);
    Ok(Some(Prefix { start, end: found.segs[k - 1].end, to, text, k, in_use, anchor: renaming, doctest }))
}

/// Where a path the move touches, written in crate `from`, reads an item it names through a re-export or a use (its
/// module `via` after the move, the item's place `item`; `public`: a public re-export): the item where it is, when
/// the module lands in another crate than the path, and than the item or the binding is private. Through it, the
/// path's crate would need a line the item's does not (a crate above it: a cycle), or read a private use no other
/// crate may; one in its own crate costs no line, and stays (a re-export only its tests compile).
fn past(from: usize, via: Option<&Place>, item: Option<Place>, public: bool) -> Option<Place> {
    item.filter(|i| via.is_some_and(|v| v.krate != from && (v.krate != i.krate || !public)))
}

/// Whether a use's leaf (`j`, binding `target`) is read in its file's text a piece holds (`holds`): by a path whose
/// first name is the name it binds (in a string or a doctest too), or an occurrence of its item, outside the use.
/// One read nowhere there is read from other files, through its module (`super::item`).
fn read_here(read: &Read, at: &Occurrences, j: usize, target: u32, holds: &dyn Fn(usize) -> bool) -> bool {
    let (Some(name), Some(&(_, (start, end)))) = (read.found[j].bound(), read.in_uses.iter().find(|(u, _)| *u == j))
    else {
        return true;
    };
    let here = |at: usize| (at < start || at >= end) && holds(at);
    let paths = read.found.iter().chain(&read.in_strings).chain(&read.in_doctests);
    paths.filter_map(|f| f.segs.first()).any(|s| s.name == *name && here(s.start))
        || at.iter().any(|(&(s, _), &sym)| sym == target && here(s))
}

/// The symbols a path the index reads nowhere (one written in a string or a doctest) names, read by name as [`resolve`]
/// reads the path: its head (in a library's file `crate`, `self`, `super` or a child module of where it is written; a
/// crate of the tree by its name, a doctest's only head), each module after it, then the item the last one holds by
/// the next name; with `facades`, the one it re-exports by that name where it holds none (a doctest's
/// `fix_a::settle`, defined in a private module below).
fn by_name(tree: &Tree, file: &File, found: &Found, facades: Option<&Facades>) -> HashMap<(usize, usize), u32> {
    let mut at = HashMap::new();
    let Some(first) = found.segs.first() else { return at };
    let scope = file.module.as_ref().filter(|_| !found.doctest).map(|m| ModPath {
        package: m.package.clone(),
        path: m.path.iter().chain(&found.inline).cloned().collect(),
    });
    let module = |m: ModPath| tree.module_syms.get(&m).map(|&n| (m, n));
    let child = |m: &ModPath, name: &str| ModPath {
        package: m.package.clone(),
        path: m.path.iter().cloned().chain([name.to_string()]).collect(),
    };
    let head = match first.kw {
        Kw::Crate => scope.map(|s| ModPath { package: s.package, path: Vec::new() }).and_then(module),
        Kw::SelfMod => scope.and_then(module),
        Kw::Super => scope.and_then(|s| s.parent()).and_then(module),
        Kw::Name => scope.and_then(|s| module(child(&s, &first.name))).or_else(|| {
            let k = tree.layout.crates.iter().find(|k| k.lib == first.name)?;
            module(ModPath { package: k.package.clone(), path: Vec::new() })
        }),
        Kw::Other => None,
    };
    let Some((mut m, n)) = head else { return at };
    at.insert((first.start, first.end), n);
    for s in &found.segs[1..] {
        let next = match s.kw {
            Kw::Super => m.parent(),
            Kw::Name => Some(child(&m, &s.name)),
            _ => None,
        };
        if let Some((next, n)) = next.and_then(module) {
            at.insert((s.start, s.end), n);
            m = next;
            continue;
        }
        let named = (m, s.name.clone());
        if s.kw == Kw::Name
            && let Some(item) = tree.item_syms.get(&named).copied().or_else(|| facades?.exported(&named))
        {
            at.insert((s.start, s.end), item);
        }
        break;
    }
    at
}

/// Whether a file (a piece) holds a symbol's definition, written in its text.
fn holds_def(tree: &Tree, file: &File, sym: u32) -> bool {
    let def = tree.index.defs.get(&sym).filter(|(p, _)| *p == file.path).and_then(|(p, i)| tree.index.files.get(p)?.get(*i));
    def.and_then(|o| Lines::new(&file.text).offset(o.line, o.col)).is_some_and(|at| file.holds(at))
}

/// A glob of a cut module that changes ([`glob_reads`]): where its use ends, what is written before its `use`
/// (attributes, visibility) and its line's indent, where its last name starts, the piece it leads to in place of the
/// one written (none where its scope reads that one), the other pieces its scope reads, and the items it imports
/// itself ([`bound_apart`]), with those a format string reads, each by its symbol and its string's start.
struct Glob {
    end: usize,
    head: String,
    indent: String,
    last: usize,
    lead: Option<String>,
    others: Vec<String>,
    imports: Imports,
    formatted: Vec<(u32, usize)>,
}

/// What a glob's scope imports by itself ([`bound_apart`]): each item's place after the move (none for an outside
/// crate's, written by its path) and its name, `as` the name read where that differs.
type Imports = Vec<(Option<Place>, String)>;

/// The globs of a cut module written outside it (a cut file's own, as a tests' module's `use super::*`, is its
/// piece's) that change: the pieces holding what its scope (its block, else its module, inner modules aside) names by
/// a bare name outside any use, where the glob's piece holds that name (a piece reads only its own text), say where it
/// leads and the globs it takes ([`led`]; it leads to its own piece, for a module of its own file it holds, as
/// `super::testing`; else to the cut module's first).
fn glob_reads(tree: &Tree, file: &File, at: &HashMap<(usize, usize), u32>) -> Vec<Glob> {
    if !file.text.contains("::*") {
        return Vec::new();
    }
    let parsed = SourceFile::parse(&file.text, Edition::Edition2024).tree();
    let all: Vec<SyntaxNode> = parsed.syntax().descendants().collect();
    let uses: Vec<(usize, usize)> = all.iter().filter(|n| n.kind() == SyntaxKind::USE).map(range).collect();
    let within = |s: usize, e: usize, ranges: &[(usize, usize)]| ranges.iter().any(|&(a, b)| a <= s && e <= b);
    let mut out = Vec::new();
    for u in all.iter().filter_map(|n| ast::Use::cast(n.clone())) {
        let (start, end) = range(u.syntax());
        let glob = u.use_tree().filter(|t| t.star_token().is_some() && t.use_tree_list().is_none());
        let Some(path) = glob.and_then(|t| t.path()).filter(|_| file.holds(start)) else { continue };
        let (segs, _) = path_segs(&path);
        let Some(last) = segs.last() else { continue };
        let named = at.get(&(last.start, last.end)).and_then(|&n| tree.index.sym(n));
        let Some(m) = named.and_then(Sym::module).filter(|m| file.module.as_ref() != Some(m)) else { continue };
        // A glob of a module its file holds inline (`super::testing::*`) is none of the file's pieces' (census 3:
        // library_ja_tests.rs): its paths are read by their own rules.
        let whole = |p: &String| tree.files.get(p).and_then(|f| f.module.as_ref()) == Some(&m);
        let Some(keys) = tree.module_files.get(&m).filter(|p| whole(p)).and_then(|p| tree.cuts.get(p)) else { continue };
        let own = at.get(&(last.start, last.end)).is_some_and(|&n| holds_def(tree, file, n));
        let lead = if own && keys.contains(&file.key) { &file.key } else { &keys[0] };
        let scope = u.syntax().parent().filter(|p| matches!(p.kind(), SyntaxKind::STMT_LIST | SyntaxKind::ITEM_LIST));
        let (from, until) = scope.as_ref().map_or((0, file.text.len()), range);
        let inner: Vec<(usize, usize)> = all
            .iter()
            .filter(|n| n.kind() == SyntaxKind::ITEM_LIST && n.parent().is_some_and(|p| p.kind() == SyntaxKind::MODULE))
            .map(range)
            .filter(|&(a, b)| from <= a && b <= until && (a, b) != (from, until))
            .collect();
        let mut read: BTreeSet<&str> = BTreeSet::new();
        for (&(s, e), &sym) in at {
            let outside = s < from || e > until || within(s, e, &inner) || within(s, e, &uses) || !file.holds(s);
            // An item of the glob's module itself: what the glob brings in (census 4: incoming's tests read the
            // catalogue's testing helpers by uses of their own, no piece of the catalogue's glob).
            let own = tree.index.sym(sym).and_then(Sym::item).is_some_and(|(im, _)| im == m);
            if outside || file.text[..s].trim_end().ends_with("::") || !own {
                continue;
            }
            if let Some(key) = tree.cut_defs.get(&sym).filter(|k| keys.contains(*k)) {
                read.insert(key.as_str());
            }
        }
        let outside = |s: usize, e: usize| s < from || e > until || within(s, e, &inner) || !file.holds(s);
        let (imports, formatted) = bound_apart(tree, (file, at), (&keys[0], keys), &outside, &|s, e| within(s, e, &uses));
        // What the glob's own piece holds its scope reads there already: no glob of itself (a joined tests' module's
        // own helpers).
        let (lead, others) = match led(keys, lead, &read, &file.key) {
            Some(led) => led,
            None if !imports.is_empty() => (None, Vec::new()),
            None => continue,
        };
        let keyword = u.use_token().map_or(start, |t| t.text_range().start().into());
        let line_start = file.text[..start].rfind('\n').map_or(0, |i| i + 1);
        let before = &file.text[line_start..start];
        out.push(Glob {
            end,
            head: file.text[start..keyword].to_string(),
            indent: if before.trim().is_empty() { before.to_string() } else { String::new() },
            last: last.start,
            lead: lead.map(String::from),
            others: others.into_iter().map(String::from).collect(),
            imports,
            formatted,
        });
    }
    out
}

/// The items a glob of a cut module (its pieces `keys`, `source` its file's first) read its scope's names through
/// that the module binds by a use of its own, where the scope goes to another crate (census 1's library_ja_tests.rs,
/// 34): a glob of a module there carries its public items alone, whichever piece keeps that use. Each read by a bare
/// name in the scope (`outside`, what is not), not bound by the scope's own uses (`in_use`) nor defined there, nor the
/// module's own (the globs'): by its place after the move and its name, as the scope then imports it (`as` the name
/// read, where a use gave the item another), or a format string's capture (`{NAME}`) in the scope; an outside crate's
/// item by the path the module's use wrote.
fn bound_apart(
    tree: &Tree,
    (file, at): (&File, &HashMap<(usize, usize), u32>),
    (source, keys): (&String, &[String]),
    outside: &dyn Fn(usize, usize) -> bool,
    in_use: &dyn Fn(usize, usize) -> bool,
) -> (Imports, Vec<(u32, usize)>) {
    if file.to == file.krate {
        return (Vec::new(), Vec::new());
    }
    let source = &tree.files[source];
    let parsed = SourceFile::parse(&source.text, Edition::Edition2024).tree();
    let items = ast::HasModuleItem::items(&parsed);
    let uses: Vec<(usize, usize)> = items.filter(|i| matches!(i, ast::Item::Use(_))).map(|i| range(i.syntax())).collect();
    let lines = Lines::new(&source.text);
    let occs = tree.index.files.get(&source.path).map_or(&[][..], Vec::as_slice);
    let in_uses = |s: usize| uses.iter().any(|&(a, b)| a <= s && s < b);
    let in_its_uses = |o: &&crate::index::Occ| lines.offset(o.line, o.col).is_some_and(in_uses);
    let bound: HashSet<u32> = occs.iter().filter(|o| !o.def).filter(in_its_uses).map(|o| o.sym).collect();
    let own: HashSet<u32> = at.iter().filter(|&(&(s, e), _)| !outside(s, e) && in_use(s, e)).map(|(_, &sym)| sym).collect();
    // An outside crate's item its uses bind: by the path a use wrote (census 3: credits.rs's `use rusqlite::{.., params}`).
    let source_read = find(&source.text);
    let source_at = occurrences_at(tree, source);
    let mut written: HashMap<u32, String> = HashMap::new();
    for &(j, _) in &source_read.in_uses {
        let leaf = &source_read.found[j];
        let (Some(first), Some(last)) = (leaf.segs.first(), leaf.segs.last()) else { continue };
        if ["crate", "self", "super"].contains(&first.name.as_str()) || !leaf.inline.is_empty() {
            continue;
        }
        if let Some(&sym) = source_at.get(&(last.start, last.end)) {
            written.entry(sym).or_insert_with(|| leaf.segs.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join("::"));
        }
    }
    let mut out: BTreeMap<String, (Option<Place>, String)> = BTreeMap::new();
    for (&(s, e), &sym) in at {
        let bare = !file.text[..s].trim_end().ends_with("::");
        if outside(s, e) || in_use(s, e) || !bare || !bound.contains(&sym) || own.contains(&sym) {
            continue;
        }
        if holds_def(tree, file, sym) || tree.cut_defs.get(&sym).is_some_and(|k| keys.contains(k)) {
            continue;
        }
        let read = &file.text[s..e];
        let outside = tree.index.sym(sym).is_some_and(|x| tree.crate_of_package(&x.package).is_none());
        if outside {
            let Some(path) = written.get(&sym) else { continue };
            let named = if path.rsplit("::").next() == Some(read) { path.clone() } else { format!("{path} as {read}") };
            out.insert(read.to_string(), (None, named));
            continue;
        }
        let Some(item) = tree.index.sym(sym).and_then(Sym::item) else { continue };
        let Some(to) = tree.cut_place(sym).or_else(|| tree.place_of(&item.0)) else { continue };
        // Read by an alias a use gave it (census 3: copies.rs's `LibraryKind as Kind`), imported by that name.
        let named = if read == item.1 { item.1.clone() } else { format!("{} as {read}", item.1) };
        out.insert(read.to_string(), (Some(to), named));
    }
    // A name a format string in the scope reads (`{KEPT_BAND_WAVE}`), which no occurrence names (census 3's analyses
    // test): the item of that name the module binds, imported as one read by name is, and noted for its widening.
    let mut formatted = Vec::new();
    let by_name: HashMap<String, u32> = bound.iter().filter_map(|&sym| Some((tree.index.sym(sym)?.item()?.1.to_string(), sym))).collect();
    let here = SourceFile::parse(&file.text, Edition::Edition2024).tree();
    for t in here.syntax().descendants_with_tokens().filter_map(|e| e.into_token()).filter(|t| t.kind() == SyntaxKind::STRING) {
        let (s, e) = (usize::from(t.text_range().start()), usize::from(t.text_range().end()));
        if outside(s, e) || in_use(s, e) {
            continue;
        }
        for (_, name) in crate::cut::format_names(t.text()) {
            let Some(&sym) = by_name.get(&name) else { continue };
            if out.contains_key(&name) || own.contains(&sym) || holds_def(tree, file, sym) || tree.cut_defs.get(&sym).is_some_and(|k| keys.contains(k)) {
                continue;
            }
            let Some(item) = tree.index.sym(sym).and_then(Sym::item) else { continue };
            let Some(to) = tree.cut_place(sym).or_else(|| tree.place_of(&item.0)) else { continue };
            out.insert(name.clone(), (Some(to), name));
            formatted.push((sym, s));
        }
    }
    (out.into_values().collect(), formatted)
}

/// The globs each glob of a cut module takes ([`glob_reads`]): one of each other piece its scope reads after it, with
/// its attributes and visibility, written from where it is. Each such glob's module is a path the code goes through
/// (`prefixes`), for the visibility and manifests the move needs.
fn globs(tree: &Tree, file: &File, reads: &[Glob], prefixes: &mut Vec<Prefix>) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for g in reads.iter().filter(|g| !g.others.is_empty() || !g.imports.is_empty()) {
        let mut text = String::new();
        for k in &g.others {
            let piece = &tree.files[k];
            let place = Place { krate: piece.to, path: piece.new_module.clone().expect("a library's file") };
            let module = tree.canonical(&place, file.lib.then_some(file.to));
            text.push_str(&format!("\n{}{}use {module}::*;", g.indent, g.head));
            prefixes.push(Prefix::inserted(g.end, place));
        }
        // An item the module bound by a use of its own: imported by itself, with the glob's attributes.
        let attrs = if g.head.contains("pub") { "" } else { g.head.as_str() };
        for (place, name) in &g.imports {
            let Some(place) = place else {
                text.push_str(&format!("\n{}{attrs}use {name};", g.indent));
                continue;
            };
            let module = tree.canonical(place, file.lib.then_some(file.to));
            text.push_str(&format!("\n{}{attrs}use {module}::{name};", g.indent));
            prefixes.push(Prefix::inserted(g.end, place.clone()));
        }
        out.push((g.end, text));
    }
    out
}

/// What [`led`] says of a glob: the piece it leads to in place of the one written, and the others it takes.
type Led<'a> = Option<(Option<&'a str>, Vec<&'a str>)>;

/// Where a glob of a cut module leads and the globs it takes after it (`keys`: the module's pieces in the cut's order;
/// `lead`: the piece it leads to as written; `read`: the pieces its scope reads; `own`: its file's piece, whose items
/// its scope reads there already): none where it reads no other piece. Else the piece it leads to in `lead`'s place,
/// the first it reads in the cut's order where it reads none of `lead` (none where it reads `lead`), and a glob of each
/// other piece it reads.
fn led<'a>(keys: &'a [String], lead: &'a str, read: &BTreeSet<&'a str>, own: &str) -> Led<'a> {
    let others: Vec<&'a str> = read.iter().copied().filter(|k| *k != lead && *k != own).collect();
    if others.is_empty() {
        return None;
    }
    if read.contains(lead) {
        return Some((None, others));
    }
    let first = keys.iter().map(String::as_str).find(|k| others.contains(k))?;
    Some((Some(first), others.into_iter().filter(|k| *k != first).collect()))
}

/// Whether module `m` is an inline module of `file`'s own module, parted between its cut file's pieces, of which this
/// piece holds a part ([`Tree::holds_part`]).
fn own_part(tree: &Tree, file: &File, m: &ModPath) -> bool {
    let own = file.module.as_ref().is_some_and(|fm| m.parent().is_some_and(|p| p.package == fm.package && p.path == fm.path));
    own && tree.inline_piece(m).is_some_and(|(_, whole)| !whole) && tree.holds_part(m, &file.key)
}

/// The crate a path is written within after the move, which it names `crate`: its file's, in a library's code; none in
/// a doctest's, a crate of its own, nor in another target's (a test's), which names the library by its name.
fn within(file: &File, found: &Found) -> Option<usize> {
    (file.lib && !found.doctest).then_some(file.to)
}

/// The module a prefix names after the move, as written: `crate` is the file's crate after the move, `self` and
/// `super` its module and parent there, a crate's name that crate, a child module's name the child of that name, and a
/// module brought in by a use the module itself (the use is kept pointing at it), or for a cut module's use, the piece
/// it leads to ([`bindings`]); each following name is a child.
fn resolve(
    tree: &Tree,
    file: &File,
    bound: &Bound,
    found: &Found,
    mods: &[Option<ModPath>],
    k: usize,
) -> Option<Place> {
    let segs = &found.segs[..k];
    let scope: Option<Vec<String>> = file.module.as_ref().map(|m| m.path.iter().chain(&found.inline).cloned().collect());
    // Where it is written after the move: its file's module there (a placed file's, by its place).
    let scope_after: Option<Vec<String>> =
        file.new_module.as_ref().map(|m| m.iter().chain(&found.inline).cloned().collect());
    let here = |path: Vec<String>| Place { krate: file.to, path };
    let lib = within(file, found).is_some();
    let mut now = match segs[0].kw {
        Kw::Crate if lib => here(Vec::new()),
        Kw::SelfMod => here(scope_after?),
        Kw::Super => here(scope_after?).parent()?,
        Kw::Name => {
            let m = mods[0].as_ref()?;
            let package = &tree.layout.crates[file.krate].package;
            let child_of_scope = lib && scope.as_ref().is_some_and(|s| {
                m.parent().is_some_and(|p| p.package == *package && p.path == *s)
            });
            if m.path.is_empty() {
                let x = tree.crate_of_package(&m.package)?;
                if lib && x == file.to {
                    return None;
                }
                Place { krate: x, path: Vec::new() }
            } else if child_of_scope {
                let mut p = scope_after?;
                p.push(segs[0].name.clone());
                here(p)
            } else if lib && own_part(tree, file, m) {
                // An inline module of the file's own module, parted between pieces, read from below it (a tests'
                // module, through its glob): this piece's part, where it holds one.
                let mut p = file.new_module.clone()?;
                p.push(segs[0].name.clone());
                here(p)
            } else {
                binding(bound, m, &found.inline, &segs[0].name).cloned().flatten().or_else(|| tree.place_of(m))?
            }
        }
        _ => return None,
    };
    for s in &segs[1..] {
        match s.kw {
            Kw::Name => now.path.push(s.name.clone()),
            Kw::Super => now = now.parent()?,
            _ => return None,
        }
    }
    Some(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `text` read, each path in it ending in one of `named` an occurrence of that name's symbol.
    fn read_naming(text: &str, named: [(&str, u32); 2]) -> (Read, Occurrences) {
        let read = find(text);
        let ends = read.found.iter().filter_map(|f| f.segs.last());
        let at = ends.filter_map(|s| named.iter().find(|(name, _)| *name == s.name).map(|&(_, sym)| ((s.start, s.end), sym))).collect();
        (read, at)
    }

    /// The uses unread in the piece holding `text`'s use and its x; its y is another piece's.
    fn unread_beside_x(text: &str, read: &Read, at: &Occurrences, value: &dyn Fn(u32) -> bool) -> Vec<usize> {
        let cut = text.find("    fn y").unwrap();
        let held = |f: &Found| f.segs.first().is_some_and(|s| s.start < cut);
        unread_where(read, at, &held, value)
    }

    fn unread_where(read: &Read, at: &Occurrences, held: &dyn Fn(&Found) -> bool, value: &dyn Fn(u32) -> bool) -> Vec<usize> {
        let decided: Vec<Option<Prefix>> = read.found.iter().map(|_| None).collect();
        unread(read, at, held, &BTreeSet::new(), &BTreeSet::new(), &decided, value)
    }

    #[test]
    fn a_use_leaf_only_other_pieces_read_leaves_this_one() {
        let text = "mod tests {\n    use super::t::{a, b};\n\n    fn x() {\n        a();\n    }\n\n    fn y() {\n        b();\n    }\n}\n";
        let (read, at) = read_naming(text, [("a", 1), ("b", 2)]);
        let leaf = |name: &str| {
            read.in_uses.iter().map(|&(j, _)| j).find(|&j| read.found[j].bound().is_some_and(|b| b == name)).unwrap()
        };
        assert_eq!(unread_beside_x(text, &read, &at, &|_| false), vec![leaf("b")], "a stays, b goes: y alone reads it");
        assert_eq!(unread_where(&read, &at, &|_| true, &|_| false), Vec::<usize>::new(), "the file whole");
    }

    /// A format string's captures: `{name}` and `{name:…}` are names, `{{name}}`, `{0}` and `{}` none.
    #[test]
    fn a_format_strings_captures_are_its_names() {
        let text = "fn f() { m!(\"{a} {b:>4} {{c}} {0} {} {d_1}\", 1); }";
        let read = find(text);
        let names: Vec<&str> = read.in_captures.iter().map(|f| f.segs[0].name.as_str()).collect();
        assert_eq!(names, ["a", "b", "d_1"]);
        assert!(read.in_captures.iter().all(|f| text[f.segs[0].start..f.segs[0].end] == f.segs[0].name), "at the names' bytes");
    }

    /// A name the piece reads only inside a format string (`format!("{HELD}…")`, census 2's folders.rs and moved.rs):
    /// that is a read, and its use's leaf stays with the piece though the name's other reads are another piece's.
    #[test]
    fn a_use_leaf_a_format_string_captures_stays() {
        let text = "mod tests {\n    use super::t::{a, HELD};\n\n    fn x() {\n        a();\n        let _ = format!(\"{HELD}-{}\", 1);\n    }\n\n    fn y() {\n        HELD.len();\n    }\n}\n";
        let (read, at) = read_naming(text, [("a", 1), ("HELD", 2)]);
        assert_eq!(unread_beside_x(text, &read, &at, &|s| s == 2), Vec::<usize>::new(), "HELD stays: x captures it");
    }

    /// A capture naming what a use binds as no const or static (census 3: `format!("A{album:02}")` of a local `album`,
    /// where testing's function `album` was imported): no read of it, a function being nothing a format string shows,
    /// and its leaf goes where its reads are another piece's.
    #[test]
    fn a_capture_of_a_functions_name_reads_no_function() {
        let text = "mod tests {\n    use super::t::{a, album};\n\n    fn x() {\n        a();\n        let album = 1;\n        let _ = format!(\"{album:02}\");\n    }\n\n    fn y() {\n        album();\n    }\n}\n";
        let (read, at) = read_naming(text, [("a", 1), ("album", 3)]);
        let album = read.in_uses.iter().map(|&(u, _)| u).find(|&u| read.found[u].bound().is_some_and(|n| n == "album")).unwrap();
        assert_eq!(unread_beside_x(text, &read, &at, &|s| s == 2), vec![album], "album goes: x's capture is its local");
    }

    #[test]
    fn a_path_through_a_reexport_in_another_crate_than_its_item_reads_it_where_it_is() {
        let at = |krate: usize| Place { krate, path: vec!["m".into()] };
        assert_eq!(past(2, Some(&at(1)), Some(at(0)), true), Some(at(0)), "the re-export lands above its item");
        assert_eq!(past(2, Some(&at(0)), Some(at(0)), true), None, "both in one crate: the path keeps its way");
        assert_eq!(past(2, Some(&at(0)), Some(at(0)), false), Some(at(0)), "a private use, from another crate");
        assert_eq!(past(1, Some(&at(1)), Some(at(0)), false), None, "a binding in the path's own crate");
        assert_eq!(past(2, None, Some(at(0)), true), None);
        assert_eq!(past(2, Some(&at(1)), None, true), None);
    }

    #[test]
    fn a_use_its_file_reads_nowhere_is_read_from_other_files() {
        let text = "use self::parts::id::{REMEMBER, taken};\nfn f() -> &'static str {\n    REMEMBER\n}\n";
        let read = find(text);
        let leaf = |name: &str| {
            read.in_uses.iter().map(|&(j, _)| j).find(|&j| read.found[j].bound().is_some_and(|b| b == name)).unwrap()
        };
        let mut at = Occurrences::new();
        for f in &read.found {
            let Some(s) = f.segs.last() else { continue };
            match s.name.as_str() {
                "taken" => at.insert((s.start, s.end), 7),
                "REMEMBER" => at.insert((s.start, s.end), 8),
                _ => None,
            };
        }
        let all = |_: usize| true;
        assert!(!read_here(&read, &at, leaf("taken"), 7, &all), "taken: no path of its file reads it");
        assert!(read_here(&read, &at, leaf("REMEMBER"), 8, &all), "REMEMBER: f reads it");
        let use_only = |at: usize| at < text.find("fn f").unwrap();
        assert!(!read_here(&read, &at, leaf("REMEMBER"), 8, &use_only), "f in another piece");
    }

    #[test]
    fn a_fences_info_makes_its_code_rust_as_rustdoc_reads_it() {
        let rust = ["", "rust", "compile_fail", "no_run", "ignore", "should_panic", "edition2021"];
        let more = ["compile_fail,E0277", "rust,text", "no_run,text", "ignore-windows", "no_run, edition2024"];
        for info in rust.iter().chain(&more) {
            assert!(rust_fence(info), "{info} is Rust");
        }
        for info in ["text", "toml", "sh", "text,no_run", "console", "E027"] {
            assert!(!rust_fence(info), "{info} is not Rust");
        }
    }

    #[test]
    fn a_doctests_paths_are_read_at_their_bytes_in_the_file() {
        let text = concat!(
            "/// A thing.\n///\n///   ```\n/// # use fix_a::m::T;\n/// let t = fix_a::m::T(1);\n",
            "/// assert!(fix_b::f());\n///   ```\n///\n/// ```text\n/// fix_c::x\n/// ```\n",
            "pub struct T(pub u32);\n//! fix_d::y\n/// ~~~compile_fail\n/// let _: fix_e::E = 1;\n",
            "fn f() {}\n",
        );
        let read = find(text);
        let at = |f: &Found| &text[f.segs[0].start..f.segs.last().map_or(0, |s| s.end)];
        let paths: Vec<&str> = read.in_doctests.iter().map(at).collect();
        assert_eq!(paths, ["fix_a::m::T", "fix_a::m::T", "assert", "fix_b::f", "fix_e::E"]);
        assert!(read.in_doctests.iter().all(|f| f.doctest));
        assert!(read.found.iter().all(|f| !f.doctest && at(f) != "fix_a::m::T"));
    }

    #[test]
    fn an_inline_modules_uses_go_after_its_last_use_held_or_its_brace() {
        let text = "mod t {\n    use super::*;\n    use a::B;\n\n    fn f() {}\n    mod u {\n        fn g() {}\n    }\n}\nmod e {}\n";
        let read = find(text);
        let at = |s: &str| text.find(s).unwrap();
        let want = |path: &[&str], open: usize, uses: Vec<(usize, usize)>, indent: &str| Inline {
            path: path.iter().map(|s| s.to_string()).collect(),
            open,
            uses,
            indent: indent.to_string(),
        };
        let glob = (at("*;") + 2, at("    use a"));
        let b = (at("B;") + 2, at("\n    fn f"));
        assert_eq!(
            read.inline,
            vec![
                want(&["t"], at("    use super"), vec![glob, b], "    "),
                want(&["t", "u"], at("        fn g"), Vec::new(), "        "),
                want(&["e"], text.len(), Vec::new(), "    "),
            ]
        );
        let t = &read.inline[0];
        assert_eq!(t.after(|_| true), b.1);
        assert_eq!(t.after(|x| x < b.0 - 1), glob.1, "a use not held is passed over");
        assert_eq!(t.after(|_| false), t.open);
    }

    #[test]
    fn a_files_paths_are_its_top_paths_and_its_use_leaves() {
        let text = "use a::{b::C, d};\npub(crate) mod m;\nmod n { fn f() -> x::Y<z::W> { super::g() } }\n";
        let read = find(text);
        let paths: Vec<Vec<String>> =
            read.found.iter().map(|f| f.segs.iter().map(|s| s.name.clone()).collect()).collect();
        assert!(paths.contains(&vec!["a".into(), "b".into(), "C".into()]));
        assert!(paths.contains(&vec!["a".into(), "d".into()]));
        assert!(paths.contains(&vec!["x".into(), "Y".into()]));
        assert!(paths.contains(&vec!["z".into(), "W".into()]));
        assert!(paths.contains(&vec!["super".into(), "g".into()]));
        assert!(read.found.iter().filter(|f| f.segs[0].name == "a").all(|f| f.use_leaf.is_some_and(|(u, _)| u == 0)));
        assert_eq!(read.uses.len(), 1, "one use with braces");
        let g = read.found.iter().find(|f| f.segs[0].name == "super").unwrap();
        assert_eq!(g.inline, vec!["n".to_string()]);
        assert_eq!(read.own.len(), 2, "the visibility and the declared module's name");
    }

    #[test]
    fn an_attributes_string_holds_paths_where_its_key_says_it_is_rust() {
        let text = "mod n {\n    struct S {\n        #[cfg_attr(test, ts(as = \"Option<crate::a::B>\"))]\n        \
                    #[serde(default = \"super::f\", rename = \"g::h\")]\n        #[ts(type = \"x::Y\")]\n        \
                    #[doc = \"z::W\"]\n        #[ts(as = \"e::\\u{46}\")]\n        b: u8,\n    }\n}\n";
        let read = find(text);
        for s in read.in_strings.iter().flat_map(|f| &f.segs) {
            assert_eq!(&text[s.start..s.end], s.name, "its bytes in the file");
        }
        let paths: Vec<Vec<&str>> =
            read.in_strings.iter().map(|f| f.segs.iter().map(|s| s.name.as_str()).collect()).collect();
        assert_eq!(paths, [&["Option"][..], &["crate", "a", "B"], &["super", "f"]], "a key's string that is Rust only");
        assert!(read.in_strings.iter().all(|f| f.inline == ["n"]), "where it is written");
        assert!(!read.found.iter().any(|f| f.segs.iter().any(|s| s.name == "B")), "none among the code's paths");
    }

    #[test]
    fn a_macros_tokens_hold_paths_too() {
        let text = "fn f() { format!(\"{}\", ::a::b(), crate::c::d(super::e), x.y::<T>(), <T as m::Tr>::g()); }\n\
                    macro_rules! n { () => { $crate::z::w() }; }\n";
        let found: Vec<(Vec<String>, bool)> = find(text)
            .found
            .iter()
            .map(|f| (f.segs.iter().map(|s| s.name.clone()).collect(), f.lead.is_some()))
            .collect();
        let path = |names: &[&str], lead: bool| (names.iter().map(|n| n.to_string()).collect::<Vec<_>>(), lead);
        for (names, lead) in [(&["a", "b"][..], true), (&["crate", "c", "d"], false), (&["super", "e"], false), (&["m", "Tr"], false)] {
            assert!(found.contains(&path(names, lead)), "{names:?}");
        }
        for names in [&["y"][..], &["g"], &["z", "w"], &["crate", "z", "w"]] {
            assert!(!found.iter().any(|(n, _)| n == &path(names, false).0), "{names:?}: no path of its own");
        }
    }

    #[test]
    fn a_reexport_is_a_pub_use_with_one_word_at_most() {
        let text =
            "pub use a::b;\nuse c::d;\npub(crate) use e::{f, g};\npub(in crate::x) use h::i;\npub(super) use j::k;\n";
        let read = find(text);
        let names: Vec<String> = read
            .reexports
            .iter()
            .map(|&(j, _)| read.found[j].segs.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join("::"))
            .collect();
        assert_eq!(names, ["a::b", "e::f", "e::g", "j::k"]);
        assert_eq!(read.reexports[1].1, read.reexports[2].1, "a use with braces' leaves share its bytes");
        let (s, e) = read.reexports[0].1;
        assert_eq!(&text[s..e], "pub use a::b;");
    }

    #[test]
    fn a_renamed_leaf_binds_its_alias() {
        let read = find("pub use a::b as c;\nuse d::{e as f, g, h as _};\nuse i::*;\n");
        let leaf = |f: &Found| {
            let path = f.segs.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join("::");
            (path, f.binds, f.alias.clone())
        };
        let leaves: Vec<_> = read.found.iter().map(leaf).collect();
        let want = |path: &str, binds: bool, alias: Option<&str>| (path.to_string(), binds, alias.map(String::from));
        let expected = [
            want("a::b", false, Some("c")),
            want("d::e", false, Some("f")),
            want("d::g", true, None),
            want("d::h", false, None),
            want("i", false, None),
        ];
        assert_eq!(leaves, expected, "a renamed leaf binds its alias; `as _` and a glob bind no name");
    }

    #[test]
    fn a_path_after_two_dots_in_a_macros_tokens_is_a_path() {
        let text = "fn f() { assert_eq!(g(&W { a: 1, ..W::default() }), (0..m::MAX).len(), x.y); }\n";
        let found: Vec<Vec<String>> = find(text).found.iter().map(|f| f.segs.iter().map(|s| s.name.clone()).collect()).collect();
        for names in [&["W", "default"][..], &["m", "MAX"]] {
            assert!(found.contains(&names.iter().map(|n| n.to_string()).collect::<Vec<_>>()), "{names:?} in {found:?}");
        }
        assert!(!found.iter().any(|f| f[0] == "y"), "a field after one dot is none");
    }

    #[test]
    fn a_visibility_in_a_macros_tokens_is_no_path() {
        let text = "m! { pub(super) struct S { pub(crate) a: u32, pub(in crate::x) b: super::T, pub(self) c: u8 } }\n";
        let found: Vec<Vec<String>> =
            find(text).found.iter().map(|f| f.segs.iter().map(|s| s.name.clone()).collect()).collect();
        let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        for vis in [&["super"][..], &["crate"], &["crate", "x"], &["x"], &["self"]] {
            assert!(!found.contains(&names(vis)), "{vis:?}: a visibility's module, no path");
        }
        assert!(found.contains(&names(&["super", "T"])), "a field's type is a path");
    }

    /// `text` with its one use with braces rewritten, by the paths its leaves take (by the leaf's index).
    fn rewritten(text: &str, want: &[(usize, &str)]) -> String {
        let read = find(text);
        let want = want.iter().map(|&(i, p)| (i, p.split("::").map(String::from).collect())).collect();
        let mut e = crate::edit::Edits::default();
        for (s, t, x) in rewrite(text, &read.uses[0], &read.found, &want, &BTreeSet::new()) {
            e.replace(s, t, x);
        }
        e.apply(text).unwrap()
    }

    #[test]
    fn a_use_whose_leaves_agree_changes_in_place() {
        let text = "use crate::{other::Kind, serve::helper};\n";
        let want = [(0, "fix_a::other::Kind"), (1, "fix_a::serve::helper")];
        assert_eq!(rewritten(text, &want), "use fix_a::{other::Kind, serve::helper};\n");
        let deeper = "use a::{b::{X, Y}, c::Z};\n";
        assert_eq!(rewritten(deeper, &[(0, "a::e::X"), (1, "a::e::Y")]), "use a::{e::{X, Y}, c::Z};\n");
        let lead = "use ::fix_a::{x::A, y::B};\n";
        assert_eq!(rewritten(lead, &[(0, "crate::x::A"), (1, "crate::y::B")]), "use crate::{x::A, y::B};\n");
    }

    #[test]
    fn a_leaf_parting_ways_leaves_as_a_use_of_its_own() {
        let text = "use fix_a::serve::{foo::Foo as Renamed, helper};\n";
        let out = "use fix_a::serve::helper;\nuse fix_b::serve::foo::Foo as Renamed;\n";
        assert_eq!(rewritten(text, &[(0, "fix_b::serve::foo::Foo")]), out);
        let lines = "use a::{\n    b::X,\n    c::Y,\n    d::Z,\n};\n";
        assert_eq!(rewritten(lines, &[(1, "e::c::Y")]), "use a::{\n    b::X,\n    d::Z,\n};\nuse e::c::Y;\n");
        let two = [(1, "e::c::Y"), (2, "e::d::Z")];
        assert_eq!(rewritten(lines, &two), "use a::b::X;\nuse e::c::Y;\nuse e::d::Z;\n", "one kept: its braces go");
        let end = "use a::{b::X, c::Y, d::Z, f::W};\n";
        let out = "use a::{b::X, c::Y};\nuse e::d::Z;\nuse e::f::W;\n";
        assert_eq!(rewritten(end, &[(2, "e::d::Z"), (3, "e::f::W")]), out, "a run at the end, after the last kept");
    }

    #[test]
    fn a_use_leaving_whole_keeps_its_place_and_its_words() {
        let text = "pub(crate) use a::{b::X, c::Y};\n";
        let out = "pub(crate) use e::b::X;\npub(crate) use f::c::Y;\n";
        assert_eq!(rewritten(text, &[(0, "e::b::X"), (1, "f::c::Y")]), out);
        let test = "mod t {\n    #[cfg(test)]\n    use a::{b, c};\n}\n";
        let out = "mod t {\n    #[cfg(test)]\n    use a::c;\n    #[cfg(test)]\n    use e::b;\n}\n";
        assert_eq!(rewritten(test, &[(0, "e::b")]), out, "its attributes and indent");
        let said = "use a::{b, c}; // why\nfn f() {}\n";
        assert_eq!(rewritten(said, &[(0, "e::b")]), "use a::c; // why\nuse e::b;\nfn f() {}\n", "after the line");
    }

    #[test]
    fn a_leaf_binding_a_module_named_anew_keeps_its_name() {
        let split = "use a::{ids, three};\n";
        assert_eq!(rewritten(split, &[(0, "b::ids::served")]), "use a::three;\nuse b::ids::served as ids;\n");
        let selfish = "use a::ids::{self, record};\n";
        let want = [(0, "b::ids::served"), (1, "b::ids::served::record")];
        assert_eq!(rewritten(selfish, &want), "use b::ids::served::{self as ids, record};\n", "a self in its braces");
        let leaf = "use crate::{ids, x::Y};\n";
        let want = [(0, "crate::ids::served"), (1, "crate::x::Y")];
        assert_eq!(rewritten(leaf, &want), "use crate::{ids::served as ids, x::Y};\n", "a leaf changing in place");
        let named = "use a::{ids as w, t};\n";
        assert_eq!(rewritten(named, &[(0, "b::ids::served")]), "use a::t;\nuse b::ids::served as w;\n", "its own name");
    }

    #[test]
    fn braces_stay_around_self_and_a_comment() {
        assert_eq!(rewritten("use a::{self, b::X};\n", &[(1, "e::b::X")]), "use a::{self};\nuse e::b::X;\n");
        let said = "use a::{\n    // b's\n    b,\n    c,\n};\n";
        assert_eq!(rewritten(said, &[(1, "e::c")]), "use a::{\n    // b's\n    b,\n};\nuse e::c;\n");
    }

    #[test]
    fn a_glob_reading_none_of_its_piece_leads_to_the_first_it_reads() {
        // The cut's order is not the keys' order.
        let keys: Vec<String> = ["x", "c", "a", "b"].map(String::from).to_vec();
        let read = |r: &[&'static str]| r.iter().copied().collect::<BTreeSet<&str>>();
        assert_eq!(led(&keys, "x", &read(&["x", "b"]), "own"), Some((None, vec!["b"])), "its piece read");
        assert_eq!(led(&keys, "x", &read(&["x", "own"]), "own"), None, "no other piece read");
        assert_eq!(led(&keys, "x", &read(&["a", "b", "c"]), "own"), Some((Some("c"), vec!["a", "b"])), "none of its");
        assert_eq!(led(&keys, "x", &read(&["b", "own"]), "own"), Some((Some("b"), vec![])), "one other piece read");
    }

    /// A use's readers' gate goes into the change its use takes already (census 9: a use written whole, `use
    /// cratarr_store::{..}` -> `use cratarr_catalogue::..`, overlapped the gate's own edit): a use written whole takes it
    /// before its text, each leaf leaving as a use of its own after the line too; a use taken away takes none; one
    /// changed inside its braces alone, or not at all, takes it over its first word.
    #[test]
    fn a_uses_gate_goes_into_the_change_it_takes() {
        let text = "//! x\nuse a::{b::C, d::E};\nfn f() {}\n";
        let (start, end) = (6, 6 + "use a::{b::C, d::E};".len());
        let gate = "#[cfg(test)]\n".to_string();
        let after = |edits: Vec<(usize, usize, String)>| vec![UseAfter { start, end, edits, names: BTreeSet::new() }];
        let gated = |mut uses: Vec<UseAfter>| {
            gate_use(&mut uses, (start, start + 3, gate.clone()), text);
            uses.into_iter().flat_map(|u| u.edits).collect::<Vec<_>>()
        };
        let whole = after(vec![(start, end, "use z::b::C;".into()), (end + 1, end + 1, "\nuse y::d::E;".into())]);
        let want = vec![(start, end, "#[cfg(test)]\nuse z::b::C;".into()), (end + 1, end + 1, "\n#[cfg(test)]\nuse y::d::E;".into())];
        assert_eq!(gated(whole), want, "written whole, a leaf of its own after it");
        assert_eq!(gated(after(vec![(start, end + 1, String::new())])), vec![(start, end + 1, String::new())], "taken away");
        let inside = after(vec![(start + 7, start + 8, String::new())]);
        let want = vec![(start + 7, start + 8, String::new()), (start, start + 3, "#[cfg(test)]\nuse".into())];
        assert_eq!(gated(inside), want, "changed inside its braces");
        assert_eq!(gated(Vec::new()), vec![(start, start + 3, "#[cfg(test)]\nuse".into())], "not changed");
    }
}
