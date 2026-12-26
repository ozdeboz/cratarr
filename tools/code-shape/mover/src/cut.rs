//! A file the plan cuts: its units part ways, some staying or going to several crates. Each crate they end in gets a
//! piece of the file: the top-level items holding its units, with what every piece shares (the text before the first
//! item, its docs and inner attributes, the dead code they allow left behind by a piece leaving the crate,
//! [`crate::inner::allowed_dead_code`]; the uses; what follows the last item). An item's chunk runs from the end of the
//! line the item before it ends on to the end of its own last line, so the blank lines and comments before an item go
//! with it. A piece is the file's text less the chunks it does not hold: every position the index gives stays where it
//! is.
//!
//! A piece holds the uses its own chunks need ([`pieces`]), a use with braces less the leaves it does not need. An item
//! holding no unit goes with the module's home (a module's declaration, or a module under a `cfg` the index's build left
//! out with no twin), follows what it names ([`follow`]: tests, impls of no method), or goes with its twin ([`twin`]:
//! the index's build left it out, a `cfg` keeping the other). An inline module holding no unit (re-exports, a tests'
//! module of its own) stays home as written, refused where what it names in the file goes elsewhere ([`Goes::Stays`]).
//! A `macro_rules!` holding no unit goes where the units calling it go, one crate ([`crate::tree`] reads them;
//! [`macro_calls`]). A private tests' module whose tests part ways splits by its tests, each piece holding the module's
//! braces around its own tests, their helpers and the module's uses they need; an inherent impl whose members part ways
//! splits by its members ([`crate::members`]).

use std::collections::BTreeSet;

use ra_ap_syntax::ast::{HasModuleItem, HasVisibility};
use ra_ap_syntax::{AstNode, Edition, SourceFile, SyntaxKind, SyntaxNode, ast};

use crate::deletions::GONE;
use crate::edit::Lines;

/// Where a chunk of a cut file goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goes {
    /// To the piece in that crate: its units'.
    To(usize),
    /// To every piece: the uses (each piece keeps those it needs), the text before the first item and after the last.
    Every,
    /// With the module's home, its first piece: a declaration of a module in a file of its own.
    Home,
    /// Where what it names in the file goes: an item under a test attribute, an impl holding no unit.
    Follows,
    /// With the module's home, as written, where what it names in the file goes there too: an inline module holding no
    /// unit (re-exports of the file's items, a tests' module of its own). Refused where those go elsewhere: its paths
    /// would name another crate's items.
    Stays,
    /// A tests' module split by its tests, or an impl by its members: its braces (the chunk less its inner chunks) to
    /// each piece holding one of its own items.
    Wrap,
}

/// A run of a cut file's text: its bytes, where it goes, and for a private tests' module that may split, its own
/// chunks (its uses going to every piece, its items following), between its braces' lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    pub start: usize,
    pub end: usize,
    pub goes: Goes,
    pub inner: Vec<Chunk>,
}

impl Chunk {
    fn new(start: usize, end: usize, goes: Goes) -> Chunk {
        Chunk { start, end, goes, inner: Vec::new() }
    }
}

/// A top-level item: its bytes, and the item.
type Item = (usize, usize, ast::Item);

/// Items sharing lines (top-level items, or an impl's members): their chunk's bytes, and the items.
pub(crate) type Run<'a, T = ast::Item> = (usize, usize, Vec<&'a (usize, usize, T)>);

/// The end of the line byte `at` is on: after its `\n`, or the text's end.
pub(crate) fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i + 1)
}

/// The start of the first line of `start..end` that is not blank (`end` when every one is).
fn past_blank_lines(text: &str, start: usize, end: usize) -> usize {
    let mut at = start;
    while at < end && text[at..line_end(text, at).min(end)].trim().is_empty() {
        at = line_end(text, at).min(end);
    }
    at
}

/// Whether a module holding no unit was left out by the index's build: under a `cfg` other than a test's (a platform's
/// own code). With no twin, it stays with the module's home; any other item left out stays refused.
fn unread(item: &ast::Item) -> bool {
    if !matches!(item, ast::Item::Module(_)) {
        return false;
    }
    // By its text: this syntax reads a `cfg`'s predicate as its own node, with no path.
    let cfg = |a: &ast::Attr| a.syntax().text().to_string().chars().filter(|c| !c.is_whitespace()).collect::<String>().starts_with("#[cfg(");
    let mut attrs = ast::HasAttrs::attrs(item);
    attrs.any(|a| cfg(&a) && !crate::units::test_attr(&a))
}

/// The `macro_rules!` items at a file's top level: each one's name, and its text's start and end.
pub fn macro_rules(text: &str) -> Vec<(String, usize, usize)> {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    file.items()
        .filter_map(|i| match i {
            ast::Item::MacroRules(m) => {
                let r = m.syntax().text_range();
                Some((ast::HasName::name(&m)?.text().to_string(), usize::from(r.start()), usize::from(r.end())))
            }
            _ => None,
        })
        .collect()
}

/// Where a file calls macro `name` by its bare name: each call's start. By its tokens, as a call inside another
/// macro's arguments is no node of its own; a comment naming it is no call.
pub fn macro_calls(text: &str, name: &str) -> Vec<usize> {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let next = |t: &ra_ap_syntax::SyntaxToken| {
        std::iter::successors(t.next_token(), ra_ap_syntax::SyntaxToken::next_token).find(|n| !n.kind().is_trivia())
    };
    file.syntax()
        .descendants_with_tokens()
        .filter_map(ra_ap_syntax::NodeOrToken::into_token)
        .filter(|t| t.kind() == SyntaxKind::IDENT && t.text() == name)
        .filter(|t| next(t).is_some_and(|n| n.kind() == SyntaxKind::BANG))
        .filter(|t| t.parent().is_none_or(|p| p.kind() != SyntaxKind::NAME))
        .map(|t| usize::from(t.text_range().start()))
        .collect()
}

/// The start and end of the top-level item holding byte `at` of a file.
pub fn item_around(text: &str, at: usize) -> Option<(usize, usize)> {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    file.items().map(|i| i.syntax().text_range()).find(|r| usize::from(r.start()) <= at && at < usize::from(r.end())).map(|r| (usize::from(r.start()), usize::from(r.end())))
}

/// Whether an item holding no unit is an inline module that stays home ([`Goes::Stays`]): braces of its own, under no
/// test attribute, read by the index's build.
fn inline(item: &ast::Item) -> bool {
    matches!(item, ast::Item::Module(m) if m.item_list().is_some()) && !follows(item) && !unread(item)
}

/// Whether an item is a test (`#[test]`, `#[tokio::test]`, with or without arguments).
fn runs_test(item: &ast::Item) -> bool {
    ast::HasAttrs::attrs(item).any(|a| {
        let t: String = a.syntax().text().to_string().split_whitespace().collect();
        t == "#[test]" || t.starts_with("#[tokio::test")
    })
}

/// Whether an item holding no unit follows what it names: an item under a test attribute, or an impl.
fn follows(item: &ast::Item) -> bool {
    matches!(item, ast::Item::Impl(_)) || ast::HasAttrs::attrs(item).any(|a| crate::units::test_attr(&a))
}

/// Each run of `items` sharing lines, the first from `from`: its chunk's bytes (from the end of the run before), and the
/// items in it.
pub(crate) fn runs<'a, T>(text: &str, items: &'a [(usize, usize, T)], from: usize) -> Vec<Run<'a, T>> {
    let mut runs: Vec<Run<T>> = Vec::new();
    for item in items {
        let end = line_end(text, item.1);
        match runs.last_mut() {
            Some(run) if item.0 < run.1 => {
                run.1 = run.1.max(end);
                run.2.push(item);
            }
            _ => {
                let start = runs.last().map_or(from, |r| r.1);
                runs.push((start, end, vec![item]));
            }
        }
    }
    runs
}

/// What makes two items beside each other twins: their kind and their name ([`twin`]); none for an item without a
/// name (a use, an impl).
pub(crate) fn twin_key(item: &SyntaxNode) -> Option<(SyntaxKind, String)> {
    Some((item.kind(), item.children().find_map(ast::Name::cast)?.text().to_string()))
}

/// The crate a run holding no unit goes to when each item in it has a twin going there: an item of the same kind and
/// name at the file's top level, in another run whose units go to one crate. Two such items compile only apart, under
/// `cfg`s that part them, and the index's build read only the one it kept (a test's twin of production's, or the other
/// way round): the one it left out goes where the one it read goes.
pub(crate) fn twin<T: AstNode>(n: usize, runs: &[Run<T>], tos: &[BTreeSet<usize>]) -> Option<usize> {
    let key = |i: &T| twin_key(i.syntax());
    let mut to = BTreeSet::new();
    for item in &runs[n].2 {
        let k = key(&item.2)?;
        let m = (0..runs.len()).find(|&m| m != n && runs[m].2.iter().any(|other| key(&other.2).as_ref() == Some(&k)))?;
        let [one] = tos[m].iter().copied().collect::<Vec<_>>()[..] else { return None };
        to.insert(one);
    }
    match to.iter().copied().collect::<Vec<_>>()[..] {
        [k] => Some(k),
        _ => None,
    }
}

/// A private tests' module's own chunks, between the line its `{` ends and the line its `}` starts: its uses going to
/// every piece, every other item following what it names. None when its braces share a line with an item, or it holds
/// none, or it has a visibility and holds tests (other files may name its items: the split before the move makes it
/// two). A visible one holding no test (a testing module, its helpers following their users) splits so.
fn inner(text: &str, item: &ast::Item) -> Option<Vec<Chunk>> {
    let ast::Item::Module(m) = item else { return None };
    if !follows(item) {
        return None;
    }
    own(text, m)
}

/// Whether a module holds a test, in itself or in a module inside it.
fn holds_tests(m: &ast::Module) -> bool {
    m.item_list().is_some_and(|l| {
        l.items().any(|i| runs_test(&i) || matches!(&i, ast::Item::Module(n) if holds_tests(n)))
    })
}

/// A tests' module's own chunks ([`inner`]); a private module inside it holding tests, alone in its run, has its own in
/// turn, so its tests may part ways as the outer module's do ([`placed_inner`]).
fn own(text: &str, m: &ast::Module) -> Option<Vec<Chunk>> {
    let list = m.item_list()?;
    if m.visibility().is_some() && list.items().any(|i| runs_test(&i)) {
        return None;
    }
    let items: Vec<Item> = list
        .items()
        .map(|i| (usize::from(i.syntax().text_range().start()), usize::from(i.syntax().text_range().end()), i))
        .collect();
    let open = line_end(text, list.l_curly_token()?.text_range().end().into());
    let close: usize = list.r_curly_token()?.text_range().start().into();
    let runs = runs(text, &items, open);
    let (first, last) = (items.first()?.0, runs.last()?.1);
    if first < open || last > close {
        return None;
    }
    let all_uses = |run: &[&Item]| run.iter().all(|(.., i)| matches!(i, ast::Item::Use(_)));
    Some(
        runs.iter()
            .map(|(s, e, run)| {
                let mut chunk = Chunk::new(*s, *e, if all_uses(run) { Goes::Every } else { Goes::Follows });
                if let [(.., ast::Item::Module(nested))] = &run[..]
                    && nested.visibility().is_none()
                    && holds_tests(nested)
                {
                    chunk.inner = own(text, nested).unwrap_or_default();
                }
                chunk
            })
            .collect(),
    )
}

/// The chunks of an inline module holding units going to several crates (a testing module whose helpers follow their
/// users), each run of its items as the file's are: to the one crate its units go to, to every piece when it holds
/// uses alone, after what it names otherwise ([`follow_fixed`]). An inline module alone in a run parts so in turn
/// where its units go to several crates, or where it is test code holding one (its other helpers follow what they
/// name); any other run holding units going to several crates is refused (an impl inside a parting module is not
/// built yet).
fn parted(path: &str, text: &str, m: &ast::Module, units: &[(usize, usize)]) -> Result<Vec<Chunk>, String> {
    let Some(list) = m.item_list() else { return Ok(Vec::new()) };
    let items: Vec<Item> = list
        .items()
        .map(|i| (usize::from(i.syntax().text_range().start()), usize::from(i.syntax().text_range().end()), i))
        .collect();
    let Some(brace) = list.l_curly_token() else { return Ok(Vec::new()) };
    let open = line_end(text, brace.text_range().end().into());
    let lines = Lines::new(text);
    let mut out = Vec::new();
    for (s, e, run) in runs(text, &items, open) {
        let to: BTreeSet<usize> = units.iter().filter(|&&(at, _)| run.iter().any(|(rs, re, _)| *rs <= at && at < *re)).map(|&(_, k)| k).collect();
        if let [(.., i @ ast::Item::Module(nested))] = &run[..]
            && nested.item_list().is_some()
            && (to.len() > 1 || (to.len() == 1 && follows(i)))
        {
            let mut chunk = Chunk::new(s, e, Goes::Wrap);
            chunk.inner = parted(path, text, nested, units)?;
            out.push(chunk);
            continue;
        }
        let goes = match to.len() {
            1 => Goes::To(*to.first().expect("one")),
            0 if run.iter().all(|(.., i)| matches!(i, ast::Item::Use(_))) => Goes::Every,
            0 => Goes::Follows,
            _ => {
                let line = lines.line_of(run[0].0) + 1;
                return Err(format!("{path}: line {line}: one item in a parting module holds units going to several crates; not built yet"));
            }
        };
        out.push(Chunk::new(s, e, goes));
    }
    Ok(out)
}

/// A cut file's chunks, in order, covering its text; `units` gives each unit's definition (a byte offset) and the crate
/// it goes to. Items on one line are one chunk. A chunk holding no unit goes to every piece when it holds uses alone,
/// home when it holds declarations of modules in files of their own, after what it names when each item in it follows
/// ([`follows`]; a private tests' module with its own chunks, [`inner`]), with its twins when each has one ([`twin`]);
/// any other is refused (where it goes is not built yet). One holding units going to several crates is refused, but for
/// an impl alone, which splits by its members ([`crate::members::split`]), and an inline module alone, which parts by
/// its items ([`parted`]).
pub fn chunks(path: &str, text: &str, units: &[(usize, usize)]) -> Result<Vec<Chunk>, String> {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let lines = Lines::new(text);
    let items: Vec<Item> = file
        .items()
        .map(|i| (usize::from(i.syntax().text_range().start()), usize::from(i.syntax().text_range().end()), i))
        .collect();
    let Some(&(first, ..)) = items.first() else { return Err(format!("{path}: no item to cut")) };
    // The text before the first item ends with the last line before it that is not blank.
    let line_start = text[..first].rfind('\n').map_or(0, |i| i + 1);
    let kept = text[..line_start].trim_end().len();
    let head = if kept == 0 { 0 } else { line_end(text, kept) };
    let mut out = vec![Chunk::new(0, head, Goes::Every)];
    let runs = runs(text, &items, head);
    let tos: Vec<BTreeSet<usize>> = runs
        .iter()
        .map(|(_, _, run)| units.iter().filter(|&&(at, _)| run.iter().any(|(s, e, _)| *s <= at && at < *e)).map(|&(_, k)| k).collect())
        .collect();
    for (n, (start, end, run)) in runs.iter().enumerate() {
        let to = &tos[n];
        let line = lines.line_of(run[0].0) + 1;
        let declares = |i: &ast::Item| match i {
            ast::Item::Module(m) => m.item_list().is_none() && !follows(i),
            _ => false,
        };
        let goes = match to.len() {
            1 => Goes::To(*to.first().expect("one")),
            0 if run.iter().all(|(.., i)| matches!(i, ast::Item::Use(_))) => Goes::Every,
            0 if run.iter().all(|(.., i)| declares(i)) => Goes::Home,
            0 if run.iter().all(|(.., i)| follows(i)) => Goes::Follows,
            0 if run.iter().all(|(.., i)| inline(i)) => Goes::Stays,
            0 => match twin(n, &runs, &tos) {
                Some(k) => Goes::To(k),
                None if run.iter().all(|(.., i)| unread(i)) => Goes::Home,
                None => {
                    let kind = format!("{:?}", run[0].2.syntax().kind()).to_lowercase();
                    return Err(format!("{path}: line {line}: a {kind} holding no unit; where it goes in a cut is not built yet"));
                }
            },
            _ => match &run[..] {
                [(.., ast::Item::Impl(_))] => Goes::Wrap,
                [(.., ast::Item::Module(m))] if m.item_list().is_some() => Goes::Wrap,
                _ => return Err(format!("{path}: line {line}: one item holds units going to several crates; not built yet")),
            },
        };
        let mut chunk = Chunk::new(*start, *end, goes);
        if let ([one], Goes::Follows) = (&run[..], goes) {
            chunk.inner = inner(text, &one.2).unwrap_or_default();
        }
        if let ([(.., ast::Item::Impl(imp))], Goes::Wrap) = (&run[..], goes) {
            chunk.inner = crate::members::split(path, text, imp, units)?;
        }
        if let ([(.., ast::Item::Module(m))], Goes::Wrap) = (&run[..], goes) {
            chunk.inner = parted(path, text, m, units)?;
        }
        out.push(chunk);
    }
    let last = runs.last().map_or(head, |r| r.1);
    if last < text.len() {
        out.push(Chunk::new(last, text.len(), Goes::Every));
    }
    Ok(out)
}

/// The one crate of `to` standing above all the others, which may use them all; `crates`, each crate's name and tier.
fn above(to: &BTreeSet<usize>, crates: &[(&str, Option<usize>)]) -> Result<usize, String> {
    let name = |k: usize| crates.get(k).map_or("?", |c| c.0);
    let all = to.iter().map(|&k| name(k)).collect::<Vec<_>>().join(", ");
    let mut tiers = Vec::new();
    for &k in to {
        let tier = crates.get(k).and_then(|c| c.1).ok_or_else(|| format!("{all}, and the spec gives {} no tier", name(k)))?;
        tiers.push((tier, k));
    }
    let top = tiers.iter().map(|&(t, _)| t).max().unwrap_or_default();
    match tiers.iter().filter(|&&(t, _)| t == top).collect::<Vec<_>>()[..] {
        [&(_, k)] => Ok(k),
        _ => Err(format!("{all}, more than one on its top tier")),
    }
}

/// Where the chunk holding byte `at` goes (in a split chunk, its inner chunk's: a tests' module's, an impl's member's).
pub fn goes_at(chunks: &[Chunk], at: usize) -> Option<Goes> {
    let chunk = chunks.iter().find(|c| c.start <= at && at < c.end)?;
    match chunk.goes {
        Goes::Wrap => goes_at(&chunk.inner, at),
        goes => Some(goes),
    }
}

/// Places the chunks going home (to `home`'s piece) and those following what they name: one naming items of the file
/// (`names`: each name's byte and its definition's, in the file) goes where they go, home when it names none; where they
/// go to several crates, to the one above the rest (`crates`: each crate's name and tier), which may use them all, and
/// is refused when none is. One naming a chunk that follows waits for it; any left waiting go home. A split impl's
/// member holding no unit and no twin ([`crate::members::split`]) is placed so too.
pub fn follow(
    path: &str,
    text: &str,
    chunks: &mut [Chunk],
    home: usize,
    names: &[(usize, usize)],
    crates: &[(&str, Option<usize>)],
) -> Result<(), String> {
    follow_fixed(path, text, chunks, home, names, crates, &[])
}

/// [`follow`], each test holding a byte of `fixed` going to its crate there (the test-moves table's,
/// [`crate::test_moves`]), its helpers with it. A tests' module that does not split ([`inner`]: one with a
/// visibility) goes where its fixed tests go, refused by each moving test where those part ways.
pub fn follow_fixed(
    path: &str,
    text: &str,
    chunks: &mut [Chunk],
    home: usize,
    names: &[(usize, usize)],
    crates: &[(&str, Option<usize>)],
    fixed: &[(usize, usize)],
) -> Result<(), String> {
    let fixed_in = |s: usize, e: usize| fixed.iter().find(|&&(at, _)| s <= at && at < e).map(|&(_, k)| k);
    for c in chunks.iter_mut().filter(|c| c.goes == Goes::Home) {
        c.goes = Goes::To(home);
    }
    loop {
        let mut placed = false;
        for i in 0..chunks.len() {
            let (s, e) = (chunks[i].start, chunks[i].end);
            // A split impl's member holding no unit (`crate::members::split`) follows as an item does.
            if chunks[i].goes == Goes::Wrap {
                let mut at = vec![i];
                let mut waiting = Vec::new();
                following(&chunks[i].inner, &mut at, &mut waiting);
                for at in waiting {
                    let (s, e) = { let c = chunk_at(chunks, &at); (c.start, c.end) };
                    if let Some(k) = followed(path, text, (s, e), chunks, names, home, crates)? {
                        chunk_at(chunks, &at).goes = Goes::To(k);
                        placed = true;
                    }
                }
                continue;
            }
            if chunks[i].goes == Goes::Stays {
                if let Some(k) = followed(path, text, (s, e), chunks, names, home, crates)? {
                    if k != home {
                        let line = Lines::new(text).line_of(e - text[s..e].trim_start().len()) + 1;
                        return Err(format!("{path}: line {line}: an inline module holding no unit names items going to another crate; not built yet"));
                    }
                    chunks[i].goes = Goes::To(home);
                    placed = true;
                }
                continue;
            }
            if chunks[i].goes != Goes::Follows {
                continue;
            }
            let outside = names.iter().filter(|&&(at, def)| s <= at && at < e && !(s <= def && def < e));
            let goes: Vec<Goes> = outside.filter_map(|&(_, def)| goes_at(chunks, def)).collect();
            if goes.iter().any(waits) {
                continue;
            }
            if !chunks[i].inner.is_empty() {
                let inner = placed_inner(path, text, &chunks[i], chunks, names, (home, crates), fixed)?;
                let to = crates_of(&inner);
                if to.len() > 1 {
                    chunks[i].inner = inner;
                    chunks[i].goes = Goes::Wrap;
                } else {
                    chunks[i].goes = Goes::To(to.first().copied().unwrap_or(home));
                }
                placed = true;
                continue;
            }
            if let Some(k) = fixed_in(s, e) {
                // A module the cut does not split holding tests the table sends to several crates: each moving one
                // refused by its name, as the module goes whole.
                let to: BTreeSet<usize> = fixed.iter().filter(|&&(at, _)| s <= at && at < e).map(|&(_, k)| k).collect();
                if to.len() > 1 {
                    let lines = Lines::new(text);
                    let name = |at: usize| text[at..].split(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or_default();
                    let short = |k: usize| crates.get(k).map_or("?", |c| c.0);
                    let said: Vec<String> = fixed
                        .iter()
                        .filter(|&&(at, k)| s <= at && at < e && k != home)
                        .map(|&(at, k)| {
                            format!(
                                "{path}: line {}: test {} goes to {}, in a tests' module that does not split (it has a visibility: other files may name its items); not built yet",
                                lines.line_of(at) + 1,
                                name(at),
                                short(k)
                            )
                        })
                        .collect();
                    return Err(said.join("\n"));
                }
                chunks[i].goes = Goes::To(k);
                placed = true;
                continue;
            }
            if let Some(k) = followed(path, text, (s, e), chunks, names, home, crates)? {
                chunks[i].goes = Goes::To(k);
                placed = true;
            }
        }
        if !placed {
            break;
        }
    }
    for c in chunks.iter_mut() {
        if c.goes == Goes::Wrap {
            settle_split(&mut c.inner, home);
        } else if matches!(c.goes, Goes::Follows | Goes::Stays) {
            c.goes = Goes::To(home);
        }
    }
    Ok(())
}

/// The chunks that follow inside a split chunk's own (`chunks`), at any depth: each one's indexes, from the file's
/// chunks down (`at`, the split chunk's).
fn following(chunks: &[Chunk], at: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
    for (i, c) in chunks.iter().enumerate() {
        at.push(i);
        match c.goes {
            Goes::Follows => out.push(at.clone()),
            Goes::Wrap => following(&c.inner, at, out),
            _ => {}
        }
        at.pop();
    }
}

/// The chunk at indexes `at`, from the file's chunks down through split chunks' own ([`following`]).
fn chunk_at<'a>(chunks: &'a mut [Chunk], at: &[usize]) -> &'a mut Chunk {
    let (first, rest) = at.split_first().expect("a chunk's indexes");
    rest.iter().fold(&mut chunks[*first], |c, &i| &mut c.inner[i])
}

/// A split chunk's own chunks still following after the placing, at any depth, home.
fn settle_split(chunks: &mut [Chunk], home: usize) {
    for c in chunks {
        match c.goes {
            Goes::Follows => c.goes = Goes::To(home),
            Goes::Wrap => settle_split(&mut c.inner, home),
            _ => {}
        }
    }
}

/// Whether a chunk going so is not placed yet: one that follows or stays waits for what it names.
fn waits(goes: &Goes) -> bool {
    matches!(goes, Goes::Follows | Goes::Stays)
}

/// Where the chunk at `(s, e)` that follows goes: where what it names in the file goes, home when it names nothing there,
/// the one above the rest where those part ways (refused when none is); none while one of them waits to be placed.
fn followed(
    path: &str,
    text: &str,
    (s, e): (usize, usize),
    chunks: &[Chunk],
    names: &[(usize, usize)],
    home: usize,
    crates: &[(&str, Option<usize>)],
) -> Result<Option<usize>, String> {
    let outside = names.iter().filter(|&&(at, def)| s <= at && at < e && !(s <= def && def < e));
    let goes: Vec<Goes> = outside.filter_map(|&(_, def)| goes_at(chunks, def)).collect();
    if goes.iter().any(waits) {
        return Ok(None);
    }
    let to: BTreeSet<usize> = goes.iter().filter_map(|g| if let Goes::To(k) = g { Some(*k) } else { None }).collect();
    Ok(Some(match to.len() {
        // One naming a deleted item goes with it ([`crate::deletions`]): it cannot compile without it.
        _ if to.contains(&GONE) => GONE,
        0 => home,
        1 => *to.first().expect("one"),
        _ => above(&to, crates).map_err(|why| {
            let line = Lines::new(text).line_of(e - text[s..e].trim_start().len()) + 1;
            format!("{path}: line {line}: names items going to several crates: {why}")
        })?,
    }))
}

/// Where a tests' module's own chunks go (`m.inner`, by number): its uses to every piece; each test (an item no other
/// item of the module names) where what it and the helpers it reaches name outside the module goes, the one above the
/// rest where those part ways, home where it names nothing; each helper with the tests reaching it, refused where those
/// part ways (copying it is not built yet), as a test where none does; an impl with its self type, as that type's
/// helper ([`impls_of`]); in a public module, an inherent impl of a type outside it with that type, refused where its
/// methods name items above that type's crate ([`inherent_outside`]), but for one holding a byte of `fixed` (a lifted
/// method's row: no impl once lifted), to that row's crate; a helper of a public module holding a byte of
/// `fixed` (its own row in the plan) to that row's crate, and what it reaches in the module with it (its impls, the
/// helpers it calls), refused where a test reaching it goes below that crate or it names items above it. Each name
/// outside the module is placed. A test holding a byte of `fixed` goes to its crate there ([`follow_fixed`]).
/// A tests' module's own chunks placed ([`by_tests`]), a module inside it with its own chunks placed so in turn: it
/// parts (its chunks each where they go) where they go to several crates, else goes whole to the one they go to.
fn placed_inner(
    path: &str,
    text: &str,
    m: &Chunk,
    chunks: &[Chunk],
    names: &[(usize, usize)],
    hc: (usize, &[(&str, Option<usize>)]),
    fixed: &[(usize, usize)],
) -> Result<Vec<Chunk>, String> {
    let goes = by_tests(path, text, m, chunks, names, hc, fixed)?;
    let mut out = m.inner.clone();
    for (c, g) in out.iter_mut().zip(goes) {
        c.goes = g;
        if c.inner.is_empty() {
            continue;
        }
        let nested = placed_inner(path, text, c, chunks, names, hc, fixed)?;
        let to = crates_of(&nested);
        if to.len() > 1 {
            c.inner = nested;
            c.goes = Goes::Wrap;
        } else if let Some(&k) = to.first() {
            c.goes = Goes::To(k);
        }
    }
    Ok(out)
}

/// The crates chunks go to, those of a parting one's own chunks too.
fn crates_of(chunks: &[Chunk]) -> BTreeSet<usize> {
    chunks
        .iter()
        .flat_map(|c| match c.goes {
            Goes::To(k) => BTreeSet::from([k]),
            Goes::Wrap => crates_of(&c.inner),
            _ => BTreeSet::new(),
        })
        .collect()
}

fn by_tests(
    path: &str,
    text: &str,
    m: &Chunk,
    chunks: &[Chunk],
    names: &[(usize, usize)],
    (home, crates): (usize, &[(&str, Option<usize>)]),
    fixed: &[(usize, usize)],
) -> Result<Vec<Goes>, String> {
    let lines = Lines::new(text);
    let line = |c: &Chunk| lines.line_of(c.end - text[c.start..c.end].trim_start().len()) + 1;
    let n = m.inner.len();
    let of = |at: usize| m.inner.iter().position(|c| c.start <= at && at < c.end);
    let (mut outer, mut calls) = (vec![BTreeSet::new(); n], vec![BTreeSet::new(); n]);
    for &(at, def) in names {
        let Some(j) = of(at) else { continue };
        if m.start <= def && def < m.end {
            if let Some(x) = of(def).filter(|&x| x != j) {
                calls[j].insert(x);
            }
        } else if let Some(Goes::To(k)) = goes_at(chunks, def) {
            outer[j].insert(k);
        }
    }
    // An impl goes where its self type goes, never on its own: the type reaches it, so it is the type's helper.
    let impls = impls_of(text, m, of);
    for &(imp, ty) in &impls {
        calls[ty].insert(imp);
    }
    // An inherent impl of a type outside a public module goes where that type goes: Rust keeps it in the type's crate,
    // and the tests calling its methods reach them through the type there, so it is no helper to copy.
    let public = public_module(text, m);
    let outside = if public { inherent_outside(text, m, of, names, chunks) } else { Vec::new() };
    for &(imp, _) in &outside {
        calls.iter_mut().for_each(|c| {
            c.remove(&imp);
        });
    }
    // What each item reaches: itself and the items it names, over and over.
    let reach = |j: usize| {
        let (mut seen, mut todo) = (BTreeSet::from([j]), vec![j]);
        while let Some(x) = todo.pop() {
            todo.extend(calls[x].iter().copied().filter(|&y| seen.insert(y)));
        }
        seen
    };
    let helper: Vec<bool> = (0..n).map(|x| (0..n).any(|j| j != x && calls[j].contains(&x))).collect();
    let place = |j: usize| -> Result<usize, String> {
        let (s, e) = (m.inner[j].start, m.inner[j].end);
        if let Some(&(_, k)) = fixed.iter().find(|&&(at, _)| s <= at && at < e) {
            return Ok(k);
        }
        let to: BTreeSet<usize> = reach(j).iter().flat_map(|&x| outer[x].iter().copied()).collect();
        match to.len() {
            // One naming a deleted item goes with it ([`crate::deletions`]): it cannot compile without it.
            _ if to.contains(&GONE) => Ok(GONE),
            0 => Ok(home),
            1 => Ok(*to.first().expect("one")),
            _ => above(&to, crates).map_err(|why| {
                format!("{path}: line {}: names items going to several crates: {why}", line(&m.inner[j]))
            }),
        }
    };
    let short = |k: usize| crates.get(k).map_or("?", |c| c.0);
    // What an item going to crate `k` reaches outside the module that goes above it (none: it goes there; one naming a
    // deleted item goes with it).
    let above_it = |j: usize, k: usize| -> Result<usize, Vec<&str>> {
        let to: BTreeSet<usize> = reach(j).iter().flat_map(|&x| outer[x].iter().copied()).collect();
        if to.contains(&GONE) {
            return Ok(GONE);
        }
        let up: Vec<&str> = to.iter().filter(|&&x| x != k && above(&BTreeSet::from([x, k]), crates) != Ok(k)).map(|&x| short(x)).collect();
        if up.is_empty() { Ok(k) } else { Err(up) }
    };
    // An impl going with its type: what its methods reach must stand at or below that type's crate.
    let with_type = |j: usize, k: usize| -> Result<usize, String> {
        above_it(j, k).map_err(|up| {
            format!(
                "{path}: line {}: an impl of a type going to {} names items going to {}, above it: its methods cannot reach them there",
                line(&m.inner[j]),
                short(k),
                up.join(", ")
            )
        })
    };
    let mut goes = vec![Goes::Every; n];
    let tests: Vec<usize> = (0..n).filter(|&j| m.inner[j].goes == Goes::Follows && !helper[j]).collect();
    let rowed_in = |j: usize| fixed.iter().any(|&(at, _)| m.inner[j].start <= at && at < m.inner[j].end);
    for &j in &tests {
        goes[j] = Goes::To(match outside.iter().find(|&&(imp, _)| imp == j) {
            Some(&(_, k)) if !rowed_in(j) => with_type(j, k)?,
            _ => place(j)?,
        });
    }
    // Public test support the plan rows on its own goes to that row's crate (home, where the row keeps it there), and
    // so does what it reaches in the module (its impls, the helpers it calls; one reached from rows to several crates
    // goes to the one below the rest, as each of them calls it, else is placed by its users): its users at or above it
    // read it there through test-utils, so it is no helper to copy.
    let helpers: Vec<usize> = (0..n).filter(|&x| m.inner[x].goes == Goes::Follows && helper[x]).collect();
    let row = |x: usize| fixed.iter().find(|&&(at, _)| m.inner[x].start <= at && at < m.inner[x].end).map(|&(_, k)| k).filter(|_| public);
    let mut rowed: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
    for &x in &helpers {
        if let Some(k) = row(x) {
            reach(x).into_iter().for_each(|y| {
                rowed[y].insert(k);
            });
        }
    }
    for &x in &helpers {
        let users: BTreeSet<usize> =
            tests.iter().filter(|&&j| reach(j).contains(&x)).filter_map(|&j| if let Goes::To(k) = goes[j] { Some(k) } else { None }).collect();
        let lowest = rowed[x].iter().copied().find(|&k| rowed[x].iter().all(|&u| u == k || above(&BTreeSet::from([u, k]), crates) == Ok(u)));
        if let Some(k) = row(x).or(lowest) {
            let below: Vec<&str> = users.iter().filter(|&&u| u != k && u != GONE && above(&BTreeSet::from([u, k]), crates) != Ok(u)).map(|&u| short(u)).collect();
            if !below.is_empty() {
                return Err(format!(
                    "{path}: line {}: a helper the plan sends to {} is used by tests going to {}, below it: they cannot reach it there",
                    line(&m.inner[x]),
                    short(k),
                    below.join(", ")
                ));
            }
            goes[x] = Goes::To(if impls.iter().any(|&(imp, _)| imp == x) {
                with_type(x, k)?
            } else {
                above_it(x, k).map_err(|up| {
                    format!(
                        "{path}: line {}: a helper the plan sends to {} names items going to {}, above it: it cannot reach them there",
                        line(&m.inner[x]),
                        short(k),
                        up.join(", ")
                    )
                })?
            });
            continue;
        }
        goes[x] = Goes::To(match users.len() {
            0 => place(x)?,
            1 => *users.first().expect("one"),
            _ => {
                let all = users.iter().map(|&k| short(k)).collect::<Vec<_>>().join(", ");
                return Err(format!("{path}: line {}: a helper of tests going to {all}; copying it is not built yet", line(&m.inner[x])));
            }
        });
    }
    Ok(goes)
}

/// Each impl of a tests' module whose self type is an item of that module, as (the impl's chunk, the type's), by
/// number (`of`: an item's chunk by its first byte). Nothing names an impl, so without its type it would be placed as a
/// test by what it names (its trait).
fn impls_of(text: &str, m: &Chunk, of: impl Fn(usize) -> Option<usize>) -> Vec<(usize, usize)> {
    let Some(list) = module_at(text, m).and_then(|x| x.item_list()) else {
        return Vec::new();
    };
    let start = |i: &ast::Item| usize::from(i.syntax().text_range().start());
    let types: Vec<(String, usize)> = list.items().filter_map(|i| Some((type_name(&i)?, of(start(&i))?))).collect();
    list.items()
        .filter_map(|i| {
            let ast::Item::Impl(imp) = &i else { return None };
            let ast::Type::PathType(t) = imp.self_ty()? else { return None };
            let name = t.path()?.segment()?.name_ref()?.text().to_string();
            let ty = types.iter().find(|(n, _)| *n == name)?.1;
            Some((of(start(&i))?, ty)).filter(|(imp, ty)| imp != ty)
        })
        .collect()
}

/// Whether the module of chunk `m` is visible outside its file (a `pub` testing module, test support for the crates
/// above), so an item of it may stay while the tests reaching it go elsewhere.
fn public_module(text: &str, m: &Chunk) -> bool {
    module_at(text, m).is_some_and(|x| x.visibility().is_some())
}

/// The module chunk `m` holds.
fn module_at(text: &str, m: &Chunk) -> Option<ast::Module> {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let within = |n: &SyntaxNode| m.start <= usize::from(n.text_range().start()) && usize::from(n.text_range().end()) <= m.end;
    file.syntax().descendants().filter_map(ast::Module::cast).find(|x| within(x.syntax()))
}

/// Each inherent impl of a tests' module whose self type is defined in the file outside that module, as (the impl's
/// chunk, by number; the crate that type goes to). `of`: an item's chunk by its first byte; `names`: each name's byte
/// and its definition's. One whose type is defined in another file is left out: this file does not say where it goes.
fn inherent_outside(
    text: &str,
    m: &Chunk,
    of: impl Fn(usize) -> Option<usize>,
    names: &[(usize, usize)],
    chunks: &[Chunk],
) -> Vec<(usize, usize)> {
    let Some(list) = module_at(text, m).and_then(|x| x.item_list()) else {
        return Vec::new();
    };
    list.items()
        .filter_map(|i| {
            let ast::Item::Impl(imp) = &i else { return None };
            if imp.trait_().is_some() {
                return None;
            }
            let ast::Type::PathType(t) = imp.self_ty()? else { return None };
            let r = t.path()?.segment()?.name_ref()?.syntax().text_range();
            let (s, e) = (usize::from(r.start()), usize::from(r.end()));
            let k = names
                .iter()
                .filter(|&&(at, def)| s <= at && at < e && !(m.start <= def && def < m.end))
                .find_map(|&(_, def)| if let Some(Goes::To(k)) = goes_at(chunks, def) { Some(k) } else { None })?;
            Some((of(usize::from(i.syntax().text_range().start()))?, k))
        })
        .collect()
}

/// The name of a type an item declares (a struct, an enum, a union, an alias).
fn type_name(item: &ast::Item) -> Option<String> {
    use ast::HasName;
    let name = match item {
        ast::Item::Struct(s) => s.name(),
        ast::Item::Enum(e) => e.name(),
        ast::Item::Union(u) => u.name(),
        ast::Item::TypeAlias(t) => t.name(),
        _ => None,
    }?;
    Some(name.text().to_string())
}

/// What a piece of a cut file holds: its bytes, and within them the leaves of uses with braces it does not need (their
/// trees' bytes, taken out of their braces).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Piece {
    pub held: Vec<(usize, usize)>,
    pub dropped: Vec<(usize, usize)>,
}

/// A use's leaf: its tree's bytes, the name it binds (none for a glob or `_`), whether it is a glob, and where the name
/// it ends in is (its last segment's, or for `self` its module's).
#[derive(Debug)]
struct Leaf {
    start: usize,
    end: usize,
    name: Option<String>,
    glob: bool,
    last: Option<usize>,
}

/// A path's last segment: its name and where it starts.
fn last_segment(tree: &ast::UseTree) -> Option<(String, usize, bool)> {
    let seg = tree.path()?.segment()?;
    let is_self = seg.self_token().is_some();
    let node = seg.name_ref().map(|n| n.syntax().clone()).unwrap_or_else(|| seg.syntax().clone());
    Some((node.text().to_string(), node.text_range().start().into(), is_self))
}

fn leaves(tree: &ast::UseTree, parent: Option<(String, usize)>, out: &mut Vec<Leaf>) {
    let last = last_segment(tree);
    if let Some(list) = tree.use_tree_list() {
        let here = last.map(|(n, at, _)| (n, at)).or(parent);
        for t in list.use_trees() {
            leaves(&t, here.clone(), out);
        }
        return;
    }
    let r = tree.syntax().text_range();
    let glob = tree.star_token().is_some();
    // A `self` binds its module's name, written before its braces.
    let named = match last {
        Some((_, _, true)) => parent,
        Some((n, at, false)) => Some((n, at)),
        None => None,
    };
    let name = match tree.rename() {
        Some(r) => ast::HasName::name(&r).map(|n| n.text().to_string()),
        None if glob => None,
        None => named.as_ref().map(|(n, _)| n.clone()),
    };
    out.push(Leaf { start: r.start().into(), end: r.end().into(), name, glob, last: named.map(|(_, at)| at) });
}

/// What each piece of a cut file holds, one per crate of `crates` (the first piece's first): its own chunks, the shared
/// ones that are no use, and each use its own chunks need. A use's leaf is needed where the name it binds is written
/// (in a format string too), where what it names is a type or trait whose items are named (a method called, through an
/// impl of it the index names with its generics too), where another use it keeps reads the name it binds as its path's
/// first name (`use …::testing as bulk;` for `use bulk::FakeAcoustid;`), and always as a glob; a use with a visibility
/// (a re-export) keeps every leaf in each piece holding it, and stays in the first
/// piece too. The first piece keeps each leaf the chunks going elsewhere do not need: what reads it there may be what
/// the index does not see (a child module's `super::` path), and one read by nothing goes with the import fixes
/// ([`crate::imports`]). A split tests' module's braces go to each piece holding one of its own
/// chunks, its uses as the file's are, by what that piece's own chunks in it need. `occs`: each occurrence the index
/// gives in the file that defines nothing, where it starts and its symbol.
pub fn pieces(text: &str, chunks: &[Chunk], occs: &[(usize, &str)], crates: &[usize]) -> Vec<Piece> {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let idents: Vec<(usize, String)> = file
        .syntax()
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| t.kind() == SyntaxKind::IDENT)
        .map(|t| (usize::from(t.text_range().start()), t.text().to_string()))
        .collect();
    // The names format strings read (`{name}`, `{name:?}`), each where it is written.
    let formatted: Vec<(usize, String)> = file
        .syntax()
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| t.kind() == SyntaxKind::STRING)
        .flat_map(|t| {
            let at = usize::from(t.text_range().start());
            format_names(t.text()).into_iter().map(move |(i, n)| (at + i, n))
        })
        .collect();
    // Each use: where it starts, whether it has a visibility, its leaves.
    let uses: Vec<(usize, bool, Vec<Leaf>)> = file
        .syntax()
        .descendants()
        .filter_map(ast::Use::cast)
        .map(|u| {
            let mut out = Vec::new();
            if let Some(t) = u.use_tree() {
                leaves(&t, None, &mut out);
            }
            (usize::from(u.syntax().text_range().start()), u.visibility().is_some(), out)
        })
        .collect();
    // Each use's path's first name and the item list it sits in, by where the use starts: a name another use of its
    // module reads (`use bulk::FakeAcoustid;`).
    let heads: std::collections::BTreeMap<usize, (Option<usize>, String)> = file
        .syntax()
        .descendants()
        .filter_map(ast::Use::cast)
        .filter_map(|u| {
            let mut path = u.use_tree()?.path()?;
            while let Some(q) = path.qualifier() {
                path = q;
            }
            let name = path.segment()?.name_ref()?.text().to_string();
            let list = u.syntax().parent().map(|p| usize::from(p.text_range().start()));
            Some((usize::from(u.syntax().text_range().start()), (list, name)))
        })
        .collect();
    let inside = |r: &[(usize, usize)], at: usize| r.iter().any(|&(s, e)| s <= at && at < e);
    // What a piece keeps of the shared chunk `c` (uses, or no item), by its own chunks `own`.
    // Whether the chunks at `within` need the leaf `l`.
    let needs = |within: &[(usize, usize)], l: &Leaf| {
        let written = idents.iter().chain(&formatted).any(|(at, t)| inside(within, *at) && l.name.as_deref() == Some(t.as_str()));
        let named: Vec<&str> = occs.iter().filter(|(at, _)| inside(within, *at)).map(|&(_, s)| s).collect();
        let types = occs.iter().filter(|(at, s)| Some(*at) == l.last && s.ends_with('#')).map(|&(_, s)| s);
        let items_of = |t: &str| {
            let name = t.trim_end_matches('#').rsplit(['/', '#', ' ']).next().unwrap_or_default();
            // An impl of the trait (or the type) as the index names it: `][Name]`, or quoted with its generics.
            let in_impl = [format!("][{name}]"), format!("][`{name}`]"), format!("][`{name}<")];
            named.iter().any(|o| o.starts_with(t) || in_impl.iter().any(|i| o.contains(i.as_str())))
        };
        l.glob || written || types.clone().any(items_of)
    };
    let shared = |c: &Chunk, own: &[(usize, usize)], away: &[(usize, usize)], first: bool, piece: &mut Piece| {
        let here: Vec<&(usize, bool, Vec<Leaf>)> = uses.iter().filter(|(at, ..)| c.start <= *at && *at < c.end).collect();
        // A leaf another use of its module reads by its path's first name is needed too, where that use is needed
        // for itself (`use …::testing as bulk;` for `use bulk::FakeAcoustid;`): the uses of a split module are
        // chunks of their own.
        let direct = |l: &Leaf| needs(own, l) || (first && !needs(away, l));
        let read_by_uses = |at: usize| -> BTreeSet<&str> {
            let list = heads.get(&at).and_then(|(l, _)| *l);
            uses.iter()
                .filter(|(other, public, ls)| *other != at && ((first && *public) || ls.iter().any(direct)))
                .filter_map(|(other, ..)| heads.get(other))
                .filter(|(l, _)| *l == list)
                .map(|(_, h)| h.as_str())
                .collect()
        };
        let needed_in = |at: usize, l: &Leaf| direct(l) || l.name.as_deref().is_some_and(|n| read_by_uses(at).contains(n));
        let kept = |u: &&(usize, bool, Vec<Leaf>)| (first && u.1) || u.2.iter().any(|l| needed_in(u.0, l));
        if here.is_empty() || here.iter().any(kept) {
            piece.held.push((c.start, c.end));
            for (at, public, ls) in here.iter().filter(|u| kept(u)) {
                // A re-export a piece keeps stays whole there: what reads it may be a glob of its module, in a piece of
                // tests (census 6: requests' track_intake.rs testing, `pub use crate::{…}` read by `super::testing::*`).
                if ls.len() > 1 && !*public {
                    piece.dropped.extend(ls.iter().filter(|l| !needed_in(*at, l)).map(|l| (l.start, l.end)));
                }
            }
        }
    };
    crates
        .iter()
        .enumerate()
        .map(|(n, &k)| {
            // Its own chunks: the file's, its own in each split chunk, and the braces of a split chunk holding one (an
            // impl's name its type and trait).
            let mine = |c: &Chunk| c.goes == Goes::To(k);
            let all = split_chunks(chunks);
            let braces = all.iter().filter(|c| owns(c, k));
            let own: Vec<(usize, usize)> = all
                .iter()
                .filter(|c| mine(c))
                .map(|c| (c.start, c.end))
                .chain(braces.flat_map(|c| [(c.start, c.inner[0].start), (c.inner[c.inner.len() - 1].end, c.end)]))
                .collect();
            // The chunks going to the other pieces: what the first keeps a use for not reading it.
            let away: Vec<(usize, usize)> =
                all.iter().filter(|c| matches!(c.goes, Goes::To(to) if to != k)).map(|c| (c.start, c.end)).collect();
            let share = |c: &Chunk, own: &[(usize, usize)], piece: &mut Piece| shared(c, own, &away, n == 0, piece);
            let mut piece = Piece::default();
            for c in chunks {
                match c.goes {
                    Goes::To(to) if to == k => piece.held.push((c.start, c.end)),
                    Goes::To(_) | Goes::Home | Goes::Follows | Goes::Stays => {}
                    Goes::Every => share(c, &own, &mut piece),
                    Goes::Wrap if owns(c, k) => hold_split(text, c, c.start, k, &mut piece, &share),
                    Goes::Wrap => {}
                }
            }
            piece
        })
        .collect()
}

/// The file's chunks with each split chunk's own after it, at any depth ([`Goes::Wrap`]).
fn split_chunks(chunks: &[Chunk]) -> Vec<&Chunk> {
    let mut out = Vec::new();
    for c in chunks {
        out.push(c);
        if c.goes == Goes::Wrap {
            out.extend(split_chunks(&c.inner));
        }
    }
    out
}

/// Whether split chunk `c` holds one of piece `k`'s own chunks, at any depth: that piece holds its braces.
fn owns(c: &Chunk, k: usize) -> bool {
    c.goes == Goes::Wrap && c.inner.iter().any(|i| i.goes == Goes::To(k) || owns(i, k))
}

/// What a piece keeps of a shared chunk inside a split one, by its own chunks there ([`hold_split`]).
type Share<'a> = dyn Fn(&Chunk, &[(usize, usize)], &mut Piece) + 'a;

/// What piece `k` holds of split chunk `c` holding one of its own ([`owns`]), from `start` (past the blank lines
/// opening the braces around it): its braces, its own chunks, the uses in it they need (`share`), and so in a split
/// chunk inside it.
fn hold_split(text: &str, c: &Chunk, start: usize, k: usize, piece: &mut Piece, share: &Share) {
    let inner_own: Vec<(usize, usize)> =
        split_chunks(&c.inner).into_iter().filter(|c| c.goes == Goes::To(k)).map(|c| (c.start, c.end)).collect();
    let (first, last) = (c.inner[0].start, c.inner[c.inner.len() - 1].end);
    piece.held.push((start, first));
    for i in &c.inner {
        // No blank line opens the braces: the first chunk held in them starts at its first line not blank.
        let opens = piece.held.last().is_some_and(|&(_, e)| e == first);
        let from = if opens { past_blank_lines(text, i.start, i.end) } else { i.start };
        match i.goes {
            Goes::To(to) if to == k => piece.held.push((from, i.end)),
            Goes::Every => share(i, &inner_own, piece),
            Goes::Wrap if owns(i, k) => hold_split(text, i, from, k, piece, share),
            _ => {}
        }
    }
    piece.held.push((last, c.end));
}

/// The names a string literal's text reads as format arguments: each `{name}` or `{name:spec}`, where it starts in
/// the text (`{{` is a brace written, no argument).
pub(crate) fn format_names(text: &str) -> Vec<(usize, String)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' && bytes.get(i + 1) == Some(&b'{') {
            i += 2;
            continue;
        }
        if bytes[i] == b'{' {
            let rest = &text[i + 1..];
            let len = rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len());
            let name = &rest[..len];
            let ends = rest[len..].starts_with('}') || rest[len..].starts_with(':');
            if ends && name.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') {
                out.push((i + 1, name.to_string()));
            }
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_format_strings_names_are_its_arguments_named() {
        let got = format_names("\"{READ} {{not}} {n:>4} {0} {} {a_b:?}\"");
        let names: Vec<&str> = got.iter().map(|(_, n)| n.as_str()).collect();
        assert_eq!(names, ["READ", "n", "a_b"]);
    }

    #[test]
    fn an_items_chunk_holds_the_blank_lines_and_comments_before_it() {
        let text = "//! The docs.\n#![allow(dead_code)]\n\nuse a::B;\n\n/// One.\nfn keep() {}\n\n// Loose.\n\nfn go() {}\n";
        let at = |s: &str| text.find(s).unwrap();
        let chunks = chunks("x.rs", text, &[(at("keep"), 0), (at("go()"), 1)]).unwrap();
        let read: Vec<(&str, Goes)> = chunks.iter().map(|c| (&text[c.start..c.end], c.goes)).collect();
        let want = vec![
            ("//! The docs.\n#![allow(dead_code)]\n", Goes::Every),
            ("\nuse a::B;\n", Goes::Every),
            ("\n/// One.\nfn keep() {}\n", Goes::To(0)),
            ("\n// Loose.\n\nfn go() {}\n", Goes::To(1)),
        ];
        assert_eq!(read, want);
    }

    #[test]
    fn items_on_one_line_are_one_chunk_and_an_item_without_units_is_refused() {
        let text = "fn a() {} fn b() {}\nfn c() {}\n";
        let at = |s: &str| text.find(s).unwrap();
        let chunks = chunks("x.rs", text, &[(at("a("), 0), (at("b("), 0), (at("c("), 1)]).unwrap();
        let read: Vec<&str> = chunks.iter().map(|c| &text[c.start..c.end]).collect();
        assert_eq!(read, vec!["", "fn a() {} fn b() {}\n", "fn c() {}\n"]);
        assert!(super::chunks("x.rs", text, &[(at("a("), 0), (at("b("), 1)]).is_err(), "one chunk, two crates");
        let other = "fn a() {}\nmacro_rules! m { () => {} }\n";
        let said = super::chunks("x.rs", other, &[(0, 0)]).unwrap_err();
        assert!(said.contains("line 2: a macro_rules holding no unit"), "{said}");
    }

    #[test]
    fn an_item_the_index_left_out_goes_where_its_twin_goes_and_one_without_a_twin_is_refused() {
        let text = "fn keep() {}\n#[cfg(not(test))]\nfn at() -> u8 { 1 }\n#[cfg(test)]\nfn at() -> u8 { 2 }\nmod at {\n    fn x() {}\n}\n";
        let (keep, read) = (text.find("keep").unwrap(), text.rfind("fn at").unwrap() + 3);
        let twins = chunks("x.rs", text, &[(keep, 0), (read, 1), (text.find("fn x").unwrap() + 3, 0)]).unwrap();
        let goes: Vec<(&str, Goes)> = twins.iter().map(|c| (&text[c.start..c.end], c.goes)).collect();
        let want = vec![
            ("", Goes::Every),
            ("fn keep() {}\n", Goes::To(0)),
            ("#[cfg(not(test))]\nfn at() -> u8 { 1 }\n", Goes::To(1)),
            ("#[cfg(test)]\nfn at() -> u8 { 2 }\n", Goes::To(1)),
            ("mod at {\n    fn x() {}\n}\n", Goes::To(0)),
        ];
        assert_eq!(goes, want, "the fn left out goes with the fn read, not with the module of its name");
        let alone = "fn keep() {}\n#[cfg(not(test))]\nfn at() -> u8 { 1 }\n";
        let said = chunks("x.rs", alone, &[(keep, 0)]).unwrap_err();
        assert!(said.contains("line 2: a fn holding no unit"), "{said}");
    }

    #[test]
    fn a_chunk_of_no_unit_goes_home_or_follows_what_it_names() {
        let text = "mod child;\n\nfn keep() {}\n\nfn go() {}\n\nimpl X for Y {}\n\n#[cfg(test)]\nmod go_tests {\n    fn t() { go() }\n}\n\n\
                    #[cfg(test)]\nmod both {\n    fn t() { keep(); go() }\n}\n";
        let at = |s: &str| text.find(s).unwrap();
        let mut chunks = chunks("x.rs", text, &[(at("keep"), 0), (at("go()"), 1)]).unwrap();
        let goes: Vec<Goes> = chunks.iter().map(|c| c.goes).collect();
        use Goes::*;
        assert_eq!(goes, vec![Every, Home, To(0), To(1), Follows, Follows, Follows]);
        // go_tests names go; the impl names nothing of the file; both names keep and go.
        let names = [(at("go() }\n}"), at("go()")), (at("keep(); go"), at("keep")), (text.rfind("go()").unwrap(), at("go()"))];
        let peers = [("a", Some(0)), ("b", Some(0))];
        let said = follow("x.rs", text, &mut chunks.clone(), 0, &names, &peers).unwrap_err();
        // In a tests' module, the test naming them.
        assert!(said.contains("line 16: names items going to several crates: a, b, more than one on its top tier"), "{said}");
        let said = follow("x.rs", text, &mut chunks.clone(), 0, &names, &[("a", Some(0)), ("b", None)]).unwrap_err();
        assert!(said.contains("a, b, and the spec gives b no tier"), "{said}");
        let mut tiered = chunks.clone();
        follow("x.rs", text, &mut tiered, 0, &names, &[("a", Some(0)), ("b", Some(1))]).unwrap();
        assert_eq!(tiered[6].goes, To(1), "both names a's keep and b's go: to b, above a");
        follow("x.rs", text, &mut chunks[..6], 0, &names[..1], &peers).unwrap();
        let goes: Vec<Goes> = chunks[..6].iter().map(|c| c.goes).collect();
        assert_eq!(goes, vec![Every, To(0), To(0), To(1), To(0), To(1)], "home, the impl home, go_tests after go");
    }

    #[test]
    fn a_tests_module_splits_by_its_tests_each_with_its_helpers() {
        let text = concat!(
            "fn keep() {}\n\nfn go() {}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    fn twice() { go() }\n\n",
            "    #[test]\n    fn k() { keep() }\n\n    #[test]\n    fn g() { twice() }\n}\n"
        );
        let at = |s: &str| text.find(s).unwrap();
        let mut chunks = chunks("x.rs", text, &[(at("keep"), 0), (at("go"), 1)]).unwrap();
        let inner: Vec<Goes> = chunks[3].inner.iter().map(|c| c.goes).collect();
        assert_eq!(inner, vec![Goes::Every, Goes::Follows, Goes::Follows, Goes::Follows], "its use and its three items");
        let names = [(at("go() }"), at("go")), (at("keep() }"), at("keep")), (at("twice() }\n}"), at("twice"))];
        follow("x.rs", text, &mut chunks, 0, &names, &[("a", None), ("b", None)]).unwrap();
        let inner: Vec<Goes> = chunks[3].inner.iter().map(|c| c.goes).collect();
        assert_eq!((chunks[3].goes, inner), (Goes::Wrap, vec![Goes::Every, Goes::To(1), Goes::To(0), Goes::To(1)]));
        let pieces = pieces(text, &chunks, &[], &[0, 1]);
        let read = |p: &Piece| p.held.iter().map(|&(s, e)| &text[s..e]).collect::<String>();
        assert_eq!(read(&pieces[0]), "fn keep() {}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn k() { keep() }\n}\n");
        assert_eq!(
            read(&pieces[1]),
            "\nfn go() {}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    fn twice() { go() }\n\n    #[test]\n    fn g() { twice() }\n}\n"
        );
    }

    #[test]
    fn a_helper_of_tests_parting_ways_is_refused_and_a_public_module_splits_holding_no_test() {
        let text = "fn keep() {}\nfn go() {}\n#[cfg(test)]\nmod tests {\n    fn both() {}\n    fn k() { keep(); both() }\n    fn g() { go(); both() }\n}\n";
        let at = |s: &str| text.find(s).unwrap();
        let mut chunks = chunks("x.rs", text, &[(at("keep"), 0), (at("go"), 1)]).unwrap();
        let names = [(at("keep();"), at("keep")), (at("go();"), at("go")), (at("both() }\n    fn g"), at("both")), (text.rfind("both()").unwrap(), at("both"))];
        let said = follow("x.rs", text, &mut chunks, 0, &names, &[("a", None), ("b", None)]).unwrap_err();
        assert!(said.contains("line 5: a helper of tests going to a, b; copying it is not built yet"), "{said}");
        // A visible one holding no test (a testing module) splits; one holding a test goes whole.
        let public = text.replace("mod tests", "pub mod tests");
        assert!(!super::chunks("x.rs", &public, &[(at("keep"), 0), (at("go"), 1)]).unwrap()[3].inner.is_empty());
        let tested = public.replace("    fn k()", "    #[test]\n    fn k()");
        assert!(super::chunks("x.rs", &tested, &[(at("keep"), 0), (at("go"), 1)]).unwrap()[3].inner.is_empty());
    }

    #[test]
    fn a_trait_impl_in_a_tests_module_goes_with_its_self_type() {
        let text = concat!(
            "fn keep() {}\ntrait Tr {}\nfn go() {}\n#[cfg(test)]\nmod tests {\n    struct F;\n\n    impl super::Tr for F {}\n\n",
            "    #[test]\n    fn k() { super::keep() }\n\n    #[test]\n    fn g() { super::go(); let _ = F; }\n}\n"
        );
        let at = |s: &str| text.find(s).unwrap();
        let units = [(at("keep"), 0), (at("Tr {}"), 0), (at("go()"), 1)];
        let mut chunks = chunks("x.rs", text, &units).unwrap();
        // The impl names the trait (crate a) and F; nothing names the impl. g names go (crate b) and F; k names keep (a).
        let names = [(at("Tr for"), at("Tr {}")), (at("F {}"), at("F;")), (at("keep() }"), at("keep")), (at("go();"), at("go()")), (at("F; }"), at("F;"))];
        let followed = follow("x.rs", text, &mut chunks, 0, &names, &[("a", Some(0)), ("b", Some(1))]);
        assert_eq!(followed, Ok(()), "the impl is no test of its own, so F is no helper of tests parting ways");
        let inner: Vec<Goes> = chunks[4].inner.iter().map(|c| c.goes).collect();
        use Goes::*;
        assert_eq!(inner, vec![To(1), To(1), To(0), To(1)], "F and its impl with g, never the impl alone by its trait");
    }

    #[test]
    fn a_pinned_helper_of_a_public_testing_module_stays_where_its_users_part_ways() {
        let text = concat!(
            "fn keep() {}\nfn go() {}\n#[cfg(any(test, feature = \"test-utils\"))]\npub mod testing {\n    pub const T0: i64 = 1;\n\n",
            "    pub fn a() -> i64 { super::keep(); T0 }\n\n    pub fn b() -> i64 { super::go(); T0 }\n}\n"
        );
        let at = |s: &str| text.find(s).unwrap();
        let mut chunks = chunks("x.rs", text, &[(at("keep"), 0), (at("go"), 1)]).unwrap();
        let names = [(at("keep();"), at("keep")), (at("go();"), at("go")), (at("T0 }\n\n"), at("T0:")), (text.rfind("T0 }").unwrap(), at("T0:"))];
        // The plan pins T0 where it is (from = to): it stays home, a's and b's crates reaching it as test support.
        let pinned = [(at("T0:"), 0)];
        let followed = follow_fixed("x.rs", text, &mut chunks, 0, &names, &[("a", Some(0)), ("b", Some(1))], &pinned);
        assert_eq!(followed, Ok(()), "a pinned helper is no helper to copy");
        let inner: Vec<Goes> = chunks[3].inner.iter().map(|c| c.goes).collect();
        use Goes::*;
        assert_eq!(inner, vec![To(0), To(0), To(1)], "T0 stays home with a; b goes to its crate");
        // In a private tests' module a pin reaches no other crate: still refused.
        let private = text.replace("pub mod testing", "mod testing");
        let mut chunks = super::chunks("x.rs", &private, &[(at("keep"), 0), (at("go"), 1)]).unwrap();
        let shift = |p: usize| if p > at("pub mod") { p - 4 } else { p };
        let names: Vec<(usize, usize)> = names.iter().map(|&(a, d)| (shift(a), shift(d))).collect();
        let said = follow_fixed("x.rs", &private, &mut chunks, 0, &names, &[("a", Some(0)), ("b", Some(1))], &[(shift(at("T0:")), 0)]).unwrap_err();
        assert!(said.contains("a helper of tests going to a, b"), "{said}");
    }

    #[test]
    fn a_helper_of_a_public_testing_module_the_plan_rows_goes_to_that_rows_crate_with_its_impls() {
        let text = concat!(
            "fn keep() {}\nfn go() {}\n#[cfg(any(test, feature = \"test-utils\"))]\npub mod testing {\n    pub struct Held(pub i64);\n\n",
            "    impl Held {\n        pub fn one() -> Held { Held(1) }\n    }\n\n",
            "    pub fn a() -> Held { super::keep(); Held::one() }\n\n    pub fn b() -> Held { super::go(); Held::one() }\n}\n"
        );
        let at = |s: &str| text.find(s).unwrap();
        let call = |n: usize| text.match_indices("Held::one").nth(n).unwrap().0;
        let units = [(at("keep"), 0), (at("go"), 2)];
        let crates = [("a", Some(0)), ("b", Some(1)), ("c", Some(2))];
        // The impl names Held; a names keep, Held and one; b names go, Held and one.
        let names = [
            (at("Held {"), at("Held(pub")),
            (at("Held(1)"), at("Held(pub")),
            (at("keep();"), at("keep")),
            (call(0), at("Held(pub")),
            (call(0) + 6, at("one()")),
            (at("go();"), at("go")),
            (call(1), at("Held(pub")),
            (call(1) + 6, at("one()")),
        ];
        // The plan rows Held from b, its file's crate, to a: it goes there, a's and c's tests reaching it as test support.
        let mut chunks = chunks("x.rs", text, &units).unwrap();
        let followed = follow_fixed("x.rs", text, &mut chunks, 1, &names, &crates, &[(at("Held(pub"), 0)]);
        assert_eq!(followed, Ok(()), "a helper rowed on its own is no helper to copy");
        let inner: Vec<Goes> = chunks[3].inner.iter().map(|c| c.goes).collect();
        use Goes::*;
        assert_eq!(inner, vec![To(0), To(0), To(0), To(2)], "Held and its impl to a, as its row says; a to a; b to c");
        // Rowed to c, above a's tests: they cannot reach it there.
        let mut chunks = super::chunks("x.rs", text, &units).unwrap();
        let said = follow_fixed("x.rs", text, &mut chunks, 1, &names, &crates, &[(at("Held(pub"), 2)]).unwrap_err();
        assert!(said.contains("line 5: a helper the plan sends to c is used by tests going to a, below it"), "{said}");
    }

    #[test]
    fn an_impl_of_an_outside_type_holding_a_row_of_its_own_goes_to_that_rows_crate() {
        let text = concat!(
            "fn keep() {}\nfn go() {}\npub struct Cat;\n#[cfg(any(test, feature = \"test-utils\"))]\npub mod testing {\n",
            "    impl super::Cat {\n        pub fn build(&self) { super::go() }\n    }\n\n    pub fn a() { super::keep(); super::Cat.build() }\n}\n"
        );
        let at = |s: &str| text.find(s).unwrap();
        let mut chunks = chunks("x.rs", text, &[(at("keep"), 0), (at("go"), 1), (at("Cat;"), 0)]).unwrap();
        let names = [(at("Cat {"), at("Cat;")), (at("go() }"), at("go")), (at("keep();"), at("keep")), (at("Cat.build"), at("Cat;")), (at("build() }"), at("build(&self)"))];
        // Its method is rowed to b (a lifted one, its impl gone once lifted): there, though Cat stays in a.
        let followed = follow_fixed("x.rs", text, &mut chunks, 0, &names, &[("a", Some(0)), ("b", Some(1))], &[(at("build(&self)"), 1)]);
        assert_eq!(followed, Ok(()), "the row places it, not its type");
        let inner: Vec<Goes> = chunks[4].inner.iter().map(|c| c.goes).collect();
        use Goes::*;
        assert_eq!(inner, vec![To(1), To(0)], "the impl to b by its row; a to a");
    }

    #[test]
    fn an_inherent_impl_of_a_type_outside_a_public_testing_module_goes_with_that_type() {
        let text = concat!(
            "fn keep() {}\nfn go() {}\nfn lift() {}\npub struct Cat;\n#[cfg(any(test, feature = \"test-utils\"))]\npub mod testing {\n",
            "    impl super::Cat {\n        pub fn a_for_tests(&self) { super::keep() }\n        pub fn b_for_tests(&self) {}\n    }\n\n",
            "    pub fn a() { super::keep(); super::Cat.a_for_tests() }\n\n    pub fn b() { super::go(); super::Cat.b_for_tests() }\n}\n"
        );
        let at = |s: &str| text.find(s).unwrap();
        let units = [(at("keep"), 0), (at("go"), 1), (at("lift"), 1), (at("Cat;"), 0)];
        let crates = [("a", Some(0)), ("b", Some(1))];
        let mut chunks = chunks("x.rs", text, &units).unwrap();
        // The impl names Cat and, in a_for_tests, keep; a names keep, Cat and a_for_tests; b names go, Cat and b_for_tests.
        let body = at("keep() }\n        pub fn b");
        let names = [
            (at("Cat {"), at("Cat;")),
            (body, at("keep")),
            (at("keep();"), at("keep")),
            (at("Cat.a_"), at("Cat;")),
            (at("a_for_tests() }"), at("a_for_tests(&self)")),
            (at("go();"), at("go")),
            (at("Cat.b_"), at("Cat;")),
            (at("b_for_tests() }"), at("b_for_tests(&self)")),
        ];
        let followed = follow("x.rs", text, &mut chunks, 0, &names, &crates);
        assert_eq!(followed, Ok(()), "the impl goes with Cat, so it is no helper of tests parting ways");
        let inner: Vec<Goes> = chunks[5].inner.iter().map(|c| c.goes).collect();
        use Goes::*;
        assert_eq!(inner, vec![To(0), To(0), To(1)], "the impl with Cat in a; a in a; b in b, calling it through Cat");
        // A method naming an item above the type's crate cannot reach it there: refused, naming that crate.
        let lifted = text.replace("{ super::keep() }", "{ super::lift() }");
        let mut chunks = super::chunks("x.rs", &lifted, &units).unwrap();
        let names: Vec<(usize, usize)> = names.iter().map(|&(a, d)| if a == body { (a, at("lift")) } else { (a, d) }).collect();
        let said = follow("x.rs", &lifted, &mut chunks, 0, &names, &crates).unwrap_err();
        assert!(said.contains("line 7: an impl of a type going to a names items going to b, above it"), "{said}");
    }

    #[test]
    fn a_piece_holds_the_uses_its_own_chunks_need() {
        let text = "use a::Tr;\nuse a::{X, Y};\nuse b::*;\npub use c::Z;\n\nfn keep(y: Y) {}\n\nfn go(x: X) { x.m() }\n";
        let at = |s: &str| text.find(s).unwrap();
        let chunks = chunks("x.rs", text, &[(at("keep"), 0), (at("go"), 1)]).unwrap();
        // The trait's method, called in go, as the index names it: by its impl.
        let tr = "rust-analyzer cargo fix-a 0.1.0 Tr#";
        let m = "rust-analyzer cargo fix-a 0.1.0 impl#[X][Tr]m().";
        let occs = [(at("Tr;"), tr), (at("m()"), m)];
        let pieces = pieces(text, &chunks, &occs, &[0, 1]);
        let read = |p: &Piece| -> Vec<&str> { p.held.iter().map(|&(s, e)| &text[s..e]).collect() };
        let x = (at("X, Y"), at("X, Y") + 1);
        let y = (at("Y}"), at("Y}") + 1);
        assert_eq!(read(&pieces[0]), vec!["", "use a::{X, Y};\n", "use b::*;\n", "pub use c::Z;\n", "\nfn keep(y: Y) {}\n"]);
        assert_eq!(pieces[0].dropped, vec![x], "Y alone of its braces, the glob, the public use in the first piece");
        assert_eq!(read(&pieces[1]), vec!["", "use a::Tr;\n", "use a::{X, Y};\n", "use b::*;\n", "\nfn go(x: X) { x.m() }\n"]);
        assert_eq!(pieces[1].dropped, vec![y], "the trait its method needs, X alone of its braces, the glob");
    }
}
