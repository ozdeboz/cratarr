//! The lifts (docs/versions/0.20.md, "The mover"): the methods the tool's table lists (`lifts.tsv`: a method lifted to
//! the top, one whose verdict frees it, a hub's function taking no receiver) become free functions in the crate the
//! plan places them in. An inherent impl's piece holding them is lifted: its lifted members come out one indent, its
//! header and closing lines going where it holds no member that stays a method ([`frame`]); where it holds one, the
//! lifted members leave it once the piece's text is written, after it ([`lifted_out`]), so it stays one impl (a
//! trait's, where the traits' pass makes it one). A member's receiver becomes a parameter named as the type in snake case
//! (`&self` a `&T`, `&mut self` a `&mut T`, `self` a `T`), and `self` in its body that parameter; `Self` in its
//! signature becomes the type's name, which the piece reads as its header did (the cut gives a piece the uses it needs
//! of its siblings). A read of a private field of the type, `self.f`, becomes `t.f()`, an accessor the type gains
//! (`t.f_field()` where it has another method `f`: [`crate::accessors`], made once with the handles' and listed for
//! the ratchet), the field staying private; a public
//! one reads as it is. `Self` heading a path in a body, `Self::f`, only names the type: it becomes the type's name, and
//! the function's path where the lifts' call sites name f, lifted too. Refused: a write to the type's field (the owner's
//! ruling), any other `Self` in a body (a method building or returning its type stays with it, the owner's ruling), a
//! type written other than by its bare name, an impl with generics, a member that is not a function, and a
//! member already naming the parameter's name.
//!
//! The call sites follow by the tool's table (`lifts-calls.tsv`: a file, the method name's span as the index gives
//! positions, the lifted unit): `x.m(a)` becomes `path::m(x, a)`, `x` borrowed as the method's receiver was unless it
//! is a reference already (a parameter or a `self` taken by reference); one taken by value is read through a
//! reference (`*x`, the method call having read a `Copy` value through it) by the type the index gives a local, a
//! parameter or a field, and a receiver it gives none for (a call's result) refuses the lift ([`by_value`]); a path naming the method (`T::m`) names the
//! function. A call inside another call, or inside a lifted body, is rewritten within it; one inside a macro call's
//! arguments, which the parser holds as tokens, is read by parsing them as an expression's ([`name_at`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ra_ap_syntax::{AstNode, Edition, SourceFile, SyntaxKind, SyntaxNode, SyntaxToken, ast};
use ra_ap_syntax::ast::{HasArgList, HasGenericParams, HasName};

use crate::accessors::{Names, self_field, struct_of, written};
use crate::cut::line_end;
use crate::edit::Lines;
use crate::impls::{named, typed_impls};
use crate::receiver::unit_sym;
use crate::tree::{File, Tree};

/// What the lifts write: each lifted impl (its piece's key, where its self type starts), for [`crate::impls::kept`],
/// and each change by file key (bytes of the text as read, and what they become).
/// The private fields lifted bodies read, kept private ([`crate::vis`]), and each type's fields read, with their types,
/// for the accessors ([`crate::accessors`]).
#[derive(Debug, Default)]
pub struct Lifts {
    pub impls: BTreeSet<(String, usize)>,
    pub edits: BTreeMap<String, Vec<(usize, usize, String)>>,
    pub fields: BTreeSet<u32>,
    pub read: BTreeMap<u32, BTreeMap<String, String>>,
    /// The lifted members of impls holding members that stay methods, by piece key: each one's type's name and its
    /// own, for [`lifted_out`]; and every lifted member, which the traits' pass leaves out of its trait.
    pub parted: BTreeMap<String, BTreeSet<(String, String)>>,
    pub methods: BTreeSet<u32>,
}

/// How a lifted method takes what it was called on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    Ref,
    Mut,
    Value,
    /// An associated function: it is called by its path alone.
    None,
}

/// One change to a file: a text, or a method call written as a call of the lifted function (around its receiver and
/// its arguments, the changes inside them made where they are: [`spliced`]).
#[derive(Clone, Debug)]
enum Change {
    Text(String),
    Call { path: String, recv: (usize, usize), prefix: &'static str, args: Option<(usize, usize)> },
}

/// The impls whose pieces the move lifts (`table`: the tool's lifts table; `handled`: the impls whose receivers become
/// handles) and the call sites the tool's `calls` table names.
pub fn plan(tree: &Tree, table: &str, handled: &BTreeSet<(String, usize)>, calls: &str) -> Result<Lifts, String> {
    let mut out = Lifts::default();
    let mut listed = BTreeSet::new();
    // Its header names its columns (unit, crate, why).
    for (unit, _) in crate::plan::table(table, "lifts")?.into_iter().filter(|(u, _)| u != "unit") {
        listed.insert(unit_sym(tree, &unit).map_err(|e| format!("lifts: {e}"))?);
    }
    if listed.is_empty() {
        return Ok(out);
    }
    let mut changes: BTreeMap<String, Vec<(usize, usize, Change)>> = BTreeMap::new();
    // Each lifted impl's piece (its key, the impl, its type's symbol and name, its lifted members, whether all are),
    // lifted once every one is found: a function's name may follow from another's ([`renamed`]).
    let mut found: Vec<Found> = Vec::new();
    let mut occurrences: HashMap<String, HashMap<(usize, usize), u32>> = HashMap::new();
    for (key, file) in tree.files.iter().filter(|(_, f)| f.lib && !tree.gone.contains(&f.path)) {
        let Some((impls, at)) = typed_impls(tree, file) else { continue };
        let at = &*occurrences.entry(key.clone()).or_insert(at);
        for (imp, ty) in impls {
            let start = usize::from(ty.syntax().text_range().start());
            if handled.contains(&(key.clone(), start)) {
                continue;
            }
            let Some((sym, name)) = named(Some(ty.clone()), at) else { continue };
            // Its members the piece holds, each by its name's symbol: lifted when the table lists every one.
            let members: Vec<(Option<u32>, String)> = imp
                .assoc_item_list()
                .into_iter()
                .flat_map(|l| l.assoc_items())
                .filter(|i| file.holds(i.syntax().text_range().start().into()))
                .map(|i| {
                    let Some(n) = i.syntax().children().find_map(ast::Name::cast) else { return (None, String::new()) };
                    let r = n.syntax().text_range();
                    (at.get(&(r.start().into(), r.end().into())).copied(), n.text().to_string())
                })
                .collect();
            let lifted: Vec<(u32, String)> = members.iter().filter_map(|(m, n)| m.filter(|m| listed.contains(m)).map(|m| (m, n.clone()))).collect();
            if lifted.is_empty() {
                continue;
            }
            out.methods.extend(lifted.iter().map(|&(m, _)| m));
            // An impl holding members that stay methods stays an impl of its type, for the impls' checks; its lifted
            // members leave it once its text is written.
            if lifted.len() == members.len() {
                out.impls.insert((key.clone(), start));
            }
            let whole = lifted.len() == members.len();
            found.push((key.clone(), imp, (sym, name), lifted, whole));
        }
    }
    let renamed = renamed(tree, &found)?;
    for (key, imp, (sym, name), lifted, whole) in &found {
        if !whole {
            let names = lifted.iter().map(|(m, n)| (name.clone(), renamed.get(m).unwrap_or(n).clone()));
            out.parted.entry(key.clone()).or_default().extend(names);
        }
        let (file, at) = (&tree.files[key], &occurrences[key]);
        for (field, f, ty) in lift(tree, file, imp, (*sym, name), at, (&listed, &renamed), changes.entry(key.clone()).or_default())? {
            out.fields.extend(field);
            out.read.entry(*sym).or_default().insert(f, ty);
        }
    }
    sites(tree, calls, &renamed, &mut changes)?;
    for (key, list) in changes {
        let text = &tree.files[&key].text;
        out.edits.entry(key).or_default().extend(spliced(text, &list));
    }
    Ok(out)
}

/// The edits a file's lifts' changes make (`list`, by bytes of `text`): each outermost change's ([`outermost`]); a
/// call of a lifted function is written around its receiver and its arguments, which stay as written for the changes
/// inside them, the lifts' own and any other step's (a module prefix of a path in an argument).
fn spliced(text: &str, list: &[(usize, usize, Change)]) -> Vec<(usize, usize, String)> {
    let inside = |a: usize, b: usize| -> Vec<(usize, usize, Change)> { list.iter().filter(|(s, e, _)| a <= *s && *e <= b).cloned().collect() };
    let mut out = Vec::new();
    for (s, e, change) in outermost(list) {
        match change {
            Change::Text(t) => out.push((*s, *e, t.clone())),
            Change::Call { path, recv, prefix, args } => {
                out.push((recv.0, recv.0, format!("{path}({prefix}")));
                out.extend(spliced(text, &inside(recv.0, recv.1)));
                match args {
                    Some((a, b)) => {
                        let comma = if text[*a..*b].trim().is_empty() { "" } else { ", " };
                        out.push((recv.1, *a, comma.to_string()));
                        out.extend(spliced(text, &inside(*a, *b)));
                    }
                    None => out.push((recv.1, *e, ")".to_string())),
                }
            }
        }
    }
    out
}

/// A lifted impl's piece: its key, the impl, its type's symbol and name, its lifted members (each one's symbol and
/// name), and whether it lifts them all.
type Found = (String, ast::Impl, (u32, String), Vec<(u32, String)>, bool);

/// The names lifted functions take other than their methods': where two or more of one name land in one module, each
/// is named by its type (`ended_as_str`, `kind_as_str`), never numbered nor merged. Refused where that name is taken
/// there already, by another such function or by an item a file landing there holds.
fn renamed(tree: &Tree, found: &[Found]) -> Result<BTreeMap<u32, String>, String> {
    let mut at: BTreeMap<(String, String), Vec<(u32, &str)>> = BTreeMap::new();
    for (key, _, (_, ty), lifted, _) in found {
        let file = &tree.files[key];
        for (m, n) in lifted {
            at.entry((file.new_path.clone(), n.clone())).or_default().push((*m, ty));
        }
    }
    let mut out = BTreeMap::new();
    for ((path, name), all) in at.iter().filter(|(_, all)| all.len() > 1) {
        let taken = items_at(tree, path);
        for &(m, ty) in all {
            let new = format!("{}_{name}", snake(ty));
            let lifted_too = at.keys().any(|(p, n)| p == path && *n == new);
            if taken.contains(&new) || lifted_too || out.values().any(|v| *v == new) {
                return Err(format!("{path}: {ty}::{name}, lifted beside another {name}, would be {new}, a name taken there"));
            }
            out.insert(m, new);
        }
    }
    Ok(out)
}

/// The names of the items the files landing at `path` hold.
fn items_at(tree: &Tree, path: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for file in tree.files.values().filter(|f| f.new_path == path) {
        let parsed = SourceFile::parse(&file.text, Edition::Edition2024).tree();
        let held = ast::HasModuleItem::items(&parsed).filter(|i| file.holds(i.syntax().text_range().start().into()));
        out.extend(held.filter_map(|i| ast::AnyHasName::cast(i.syntax().clone())?.name()).map(|n| n.text().to_string()));
    }
    out
}

/// A type's name in snake case: the name its receiver parameter takes.
fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.extend(c.to_lowercase());
    }
    out
}

/// The changes lifting `imp`'s members its piece holds that the table lists (`listed`, each named as `renamed` says;
/// `sym`, `name`: its type), and the private fields of the type they read (each field's symbol, its name and its type).
fn lift(
    tree: &Tree,
    file: &File,
    imp: &ast::Impl,
    (sym, name): (u32, &str),
    occurrences: &HashMap<(usize, usize), u32>,
    (listed, renamed): (&BTreeSet<u32>, &BTreeMap<u32, String>),
    changes: &mut Vec<(usize, usize, Change)>,
) -> Result<Vec<(Option<u32>, String, String)>, String> {
    let mut reads = Vec::new();
    let mut fields: Option<Vec<(String, bool, String)>> = None;
    let mut names = Names::default();
    let text = &file.text;
    let lines = Lines::new(text);
    let line = |at: usize| lines.line_of(at) + 1;
    let impl_at = usize::from(imp.syntax().text_range().start());
    let bare = matches!(imp.self_ty(), Some(ast::Type::PathType(p)) if p.path().is_some_and(|p| p.qualifier().is_none()));
    if !bare {
        return Err(format!("{}: line {}: lifting an impl of a type written by its path is not built yet", file.path, line(impl_at)));
    }
    let ty_path = name.to_string();
    if imp.generic_param_list().is_some() || imp.self_ty().is_some_and(|t| t.syntax().descendants().any(|n| ast::GenericArgList::can_cast(n.kind()))) {
        return Err(format!("{}: line {}: lifting an impl with generics is not built yet", file.path, line(impl_at)));
    }
    let list = imp.assoc_item_list().ok_or_else(|| format!("{}: line {}: an impl without braces", file.path, line(impl_at)))?;
    if list.l_curly_token().is_none() || list.r_curly_token().is_none() {
        return Err(format!("{}: line {}: an impl without braces", file.path, line(impl_at)));
    }
    let line_start = |at: usize| lines.offset(u32::try_from(lines.line_of(at)).unwrap_or(u32::MAX), 0).unwrap_or(at);
    let lifted = |i: &ast::AssocItem| {
        let r = i.syntax().children().find_map(ast::Name::cast).map(|n| n.syntax().text_range());
        r.and_then(|r| occurrences.get(&(r.start().into(), r.end().into()))).is_some_and(|s| listed.contains(s))
    };
    let members: Vec<(ast::AssocItem, bool)> = list.assoc_items().filter(|i| file.holds(i.syntax().text_range().start().into())).map(|i| {
        let l = lifted(&i);
        (i, l)
    }).collect();
    changes.extend(frame(text, imp, &members).into_iter().map(|(s, e, t)| (s, e, Change::Text(t))));
    let param = snake(name);
    for item in members.into_iter().filter(|(_, l)| *l).map(|(i, _)| i) {
        let at = usize::from(item.syntax().text_range().start());
        let ast::AssocItem::Fn(f) = item else {
            return Err(format!("{}: line {}: lifting an impl's member that is not a function is not built yet", file.path, line(at)));
        };
        let fname = f.name().map(|n| n.text().to_string()).unwrap_or_default();
        // A function named other than its method ([`renamed`]): its name written so.
        let named_as = f.name().and_then(|n| occurrences.get(&(n.syntax().text_range().start().into(), n.syntax().text_range().end().into())));
        if let (Some(new), Some(n)) = (named_as.and_then(|m| renamed.get(m)), f.name()) {
            changes.push((n.syntax().text_range().start().into(), n.syntax().text_range().end().into(), Change::Text(new.clone())));
        }
        // The parameter is added to a member taking self alone, and meets only the name standing alone.
        let takes_self = f.param_list().and_then(|p| p.self_param()).is_some();
        let names_it = takes_self && f.syntax().descendants_with_tokens().filter_map(|e| e.into_token()).any(|t| t.kind() == SyntaxKind::IDENT && t.text() == param && stands_alone(&t));
        if names_it {
            return Err(format!("{}: line {}: {name}::{fname}, lifted, already names {param}", file.path, line(at)));
        }
        // One indent less on each of its lines.
        for n in lines.line_of(line_start(at))..=lines.line_of(item_end(&f)) {
            let Some(s) = lines.offset(u32::try_from(n).unwrap_or(u32::MAX), 0) else { continue };
            if text[s..].starts_with("    ") {
                changes.push((s, s + 4, Change::Text(String::new())));
            }
        }
        if let Some(sp) = f.param_list().and_then(|p| p.self_param()) {
            if sp.ty().is_some() {
                return Err(format!("{}: line {}: {name}::{fname}'s receiver has a type written; lifting it is not built yet", file.path, line(at)));
            }
            let borrow = match (sp.amp_token(), sp.lifetime(), sp.mut_token()) {
                (Some(_), lt, m) => format!("&{}{}", lt.map(|l| format!("{l} ")).unwrap_or_default(), if m.is_some() { "mut " } else { "" }),
                (None, _, m) => if m.is_some() { "mut ".to_string() } else { String::new() },
            };
            let r = sp.syntax().text_range();
            let typed = if sp.amp_token().is_some() { format!("{param}: {borrow}{ty_path}") } else { format!("{borrow}{param}: {ty_path}") };
            changes.push((r.start().into(), r.end().into(), Change::Text(typed)));
        }
        let body = f.body().map(|b| b.syntax().text_range());
        for token in f.syntax().descendants_with_tokens().filter_map(|e| e.into_token()) {
            let r = token.text_range();
            let inside = body.is_some_and(|b| b.contains_range(r));
            match token.kind() {
                SyntaxKind::SELF_KW if inside => changes.push((r.start().into(), r.end().into(), Change::Text(param.clone()))),
                SyntaxKind::SELF_TYPE_KW if inside && !heads_a_path(&token) => {
                    return Err(format!(
                        "{}: line {}: {name}::{fname}, lifted, names Self in its body other than as a path's head: a method building its type stays with it (the owner's ruling)",
                        file.path,
                        line(r.start().into())
                    ));
                }
                SyntaxKind::SELF_TYPE_KW => changes.push((r.start().into(), r.end().into(), Change::Text(ty_path.clone()))),
                _ => {}
            }
        }
        for e in f.syntax().descendants().filter_map(ast::FieldExpr::cast) {
            let Some(n) = self_field(&e) else { continue };
            let field = n.text().to_string();
            if fields.is_none() {
                fields = Some(struct_of(tree, sym)?.fields);
            }
            let Some((_, public, ty)) = fields.iter().flatten().find(|(x, ..)| *x == field) else { continue };
            let begin = usize::from(e.syntax().text_range().start());
            if written(&e) {
                return Err(format!("{}: line {}: {name}::{fname}, lifted, writes its type's field {field}: refused", file.path, line(begin)));
            }
            if *public {
                continue;
            }
            let r = n.syntax().text_range();
            let field_sym = occurrences.get(&(r.start().into(), r.end().into())).copied();
            let (accessor, _) = names.of(tree, sym, &field, ty)?;
            changes.push((begin, e.syntax().text_range().end().into(), Change::Text(format!("{param}.{accessor}()"))));
            reads.push((field_sym, field, ty.clone()));
        }
    }
    Ok(reads)
}

/// The changes framing a lifted impl's piece (`members`: the members it holds, each with whether it is lifted): the
/// header's lines (its docs and attributes with it) and the closing line go where every member is lifted; none where
/// one stays a method, the impl staying ([`lifted_out`]).
fn frame(text: &str, imp: &ast::Impl, members: &[(ast::AssocItem, bool)]) -> Vec<(usize, usize, String)> {
    if !members.iter().all(|(_, l)| *l) {
        return Vec::new();
    }
    let lines = Lines::new(text);
    let line_start = |at: usize| lines.offset(u32::try_from(lines.line_of(at)).unwrap_or(u32::MAX), 0).unwrap_or(at);
    let Some((open, close)) = imp.assoc_item_list().and_then(|l| Some((l.l_curly_token()?, l.r_curly_token()?))) else { return Vec::new() };
    let impl_at = usize::from(imp.syntax().text_range().start());
    let close_at = usize::from(close.text_range().start());
    vec![(line_start(impl_at), line_end(text, open.text_range().end().into()), String::new()), (line_start(close_at), line_end(text, close_at), String::new())]
}

/// A piece's text once its changes are made, each of `names`' members (its type's name, its own) taken out of the
/// impl of that type holding it with members that stay methods (a trait's impl, the traits' pass having made it one),
/// and written after that impl, as the lift left it.
pub fn lifted_out(text: &str, names: &BTreeSet<(String, String)>) -> String {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let lines = Lines::new(text);
    let line_start = |at: usize| lines.offset(u32::try_from(lines.line_of(at)).unwrap_or(u32::MAX), 0).unwrap_or(at);
    let start = |i: &ast::AssocItem| line_start(i.syntax().text_range().start().into());
    let end = |i: &ast::AssocItem| line_end(text, i.syntax().text_range().end().into());
    let mut changes: Vec<(usize, usize, String)> = Vec::new();
    for imp in file.syntax().descendants().filter_map(ast::Impl::cast) {
        let ty = imp.self_ty().and_then(|t| if let ast::Type::PathType(p) = t { p.path()?.segment()?.name_ref() } else { None });
        let (Some(ty), Some(list)) = (ty.map(|n| n.text().to_string()), imp.assoc_item_list()) else { continue };
        let (Some(open), Some(close)) = (list.l_curly_token(), list.r_curly_token()) else { continue };
        let out = |i: &ast::AssocItem| matches!(i, ast::AssocItem::Fn(f) if f.name().is_some_and(|n| names.contains(&(ty.clone(), n.text().to_string()))));
        let members: Vec<(ast::AssocItem, bool)> = list.assoc_items().map(|i| {
            let o = out(&i);
            (i, o)
        }).collect();
        if !members.iter().any(|(_, o)| *o) || members.iter().all(|(_, o)| *o) {
            continue;
        }
        // Each run of them leaves with the blank lines before it (after the header, for a first run: those after it).
        let mut moved = Vec::new();
        let mut n = 0;
        while n < members.len() {
            if !members[n].1 {
                n += 1;
                continue;
            }
            let mut m = n;
            while m + 1 < members.len() && members[m + 1].1 {
                m += 1;
            }
            let (from, to) = if n == 0 { (line_end(text, open.text_range().end().into()), start(&members[m + 1].0)) } else { (end(&members[n - 1].0), end(&members[m].0)) };
            changes.push((from, to, String::new()));
            moved.push(text[start(&members[n].0)..end(&members[m].0)].to_string());
            n = m + 1;
        }
        let after = line_end(text, close.text_range().end().into());
        changes.push((after, after, format!("\n{}", moved.join("\n"))));
    }
    applied(text, changes)
}

/// `text` with `changes` (bytes replaced, and what replaces them) made, from the last on: none may overlap.
pub(crate) fn applied(text: &str, mut changes: Vec<(usize, usize, String)>) -> String {
    changes.sort_by_key(|&(s, e, _)| std::cmp::Reverse((s, e)));
    let mut out = text.to_string();
    for (s, e, t) in changes {
        out.replace_range(s..e, &t);
    }
    out
}

/// Where an item's text ends: before the newline its last line ends with.
fn item_end(f: &ast::Fn) -> usize {
    usize::from(f.syntax().text_range().end()).saturating_sub(1)
}

/// The path naming the function a lifted method `sym` becomes, from code in crate `from`: its piece's module's, then
/// the inline modules it is written in (a testing module's helper, [`crate::cut`]'s parting module).
fn function_path(tree: &Tree, sym: u32, name: &str, from: usize) -> Result<String, String> {
    let file = tree.def_key(sym).and_then(|k| tree.files.get(k));
    let home = crate::syms::Sym::parse(&tree.index.names[sym as usize]).and_then(|s| s.home());
    let inline = |f: &crate::tree::File| -> Vec<String> {
        let (Some(was), Some(home)) = (f.module.as_ref(), home.as_ref()) else { return Vec::new() };
        home.path.strip_prefix(&was.path[..]).map(<[String]>::to_vec).unwrap_or_default()
    };
    let module = file.and_then(|f| Some(crate::tree::Place { krate: f.to, path: [f.new_module.clone()?, inline(f)].concat() }));
    let place = module.ok_or_else(|| format!("{}: where it is after the move is not read", tree.index.names[sym as usize]))?;
    Ok(format!("{}::{name}", tree.canonical(&place, Some(from))))
}

/// Each lifted method's name and form, by its unit, read from its definition.
fn method(tree: &Tree, unit: &str) -> Result<(u32, String, Form), String> {
    let sym = unit_sym(tree, unit)?;
    let (path, i) = tree.index.defs.get(&sym).ok_or_else(|| format!("{unit}: the index defines no such item"))?;
    let file = tree.files.get(path).ok_or_else(|| format!("{unit}: its file is not read"))?;
    let o = tree.index.files[path][*i];
    let at = Lines::new(&file.text).offset(o.line, o.col).ok_or_else(|| format!("{unit}: outside its file"))?;
    let syntax = SourceFile::parse(&file.text, Edition::Edition2024).tree();
    let f = syntax
        .syntax()
        .descendants()
        .filter_map(ast::Fn::cast)
        .find(|f| f.name().is_some_and(|n| usize::from(n.syntax().text_range().start()) == at))
        .ok_or_else(|| format!("{unit}: not a function"))?;
    let name = f.name().map(|n| n.text().to_string()).unwrap_or_default();
    let form = match f.param_list().and_then(|p| p.self_param()) {
        None => Form::None,
        Some(sp) if sp.amp_token().is_none() => Form::Value,
        Some(sp) if sp.mut_token().is_some() => Form::Mut,
        Some(_) => Form::Ref,
    };
    Ok((sym, name, form))
}

/// The call sites the tool's table names (columns file, line, col, end_line, end_col, unit; positions as the index
/// gives them), each in the file or piece holding it.
fn sites(tree: &Tree, table: &str, renamed: &BTreeMap<u32, String>, changes: &mut BTreeMap<String, Vec<(usize, usize, Change)>>) -> Result<(), String> {
    let mut rows = table.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let Some(head) = rows.next() else { return Ok(()) };
    let head: Vec<&str> = head.split('\t').collect();
    let col = |name: &str| head.iter().position(|c| *c == name).ok_or_else(|| format!("lifts' calls: no {name} column"));
    let cols = [col("file")?, col("line")?, col("col")?, col("end_line")?, col("end_col")?, col("unit")?];
    let mut methods: HashMap<String, (u32, String, Form)> = HashMap::new();
    let mut parsed: HashMap<String, SyntaxNode> = HashMap::new();
    let mut occurrences: HashMap<String, crate::paths::Occurrences> = HashMap::new();
    for row in rows {
        let cells: Vec<&str> = row.split('\t').collect();
        let cell = |i: usize| cells.get(cols[i]).copied().ok_or_else(|| format!("lifts' calls: {row}: too few columns"));
        let n = |i: usize| cell(i)?.parse::<u32>().map_err(|_| format!("lifts' calls: {row}: not a position"));
        let (path, from, to, unit) = (cell(0)?, (n(1)?, n(2)?), (n(3)?, n(4)?), cell(5)?);
        // As the receivers' call sites are found ([`crate::receiver`]): in the file or piece holding the span.
        let (key, s, e) = tree.span_held(path, from, to).ok_or_else(|| format!("lifts' calls: {row}: no file of the move holds it"))?;
        if !methods.contains_key(unit) {
            methods.insert(unit.to_string(), method(tree, unit)?);
        }
        let (sym, name, form) = methods[unit].clone();
        let name = renamed.get(&sym).cloned().unwrap_or(name);
        let file = &tree.files[&key];
        let root = parsed.entry(key.clone()).or_insert_with(|| SourceFile::parse(&file.text, Edition::Edition2024).tree().syntax().clone());
        let fpath = function_path(tree, sym, &name, file.to)?;
        let at = occurrences.entry(key.clone()).or_insert_with(|| crate::paths::occurrences_at(tree, file));
        let typed = |span: (usize, usize)| at.get(&span).and_then(|&n| tree.index.type_of(&file.path, n)).map(str::to_string);
        let change = call(root, (s, e), fpath, (form, &typed)).map_err(|why| format!("lifts' calls: {row}: {why}"))?;
        changes.entry(key).or_default().push(change);
    }
    Ok(())
}

/// The change a call site at the method name `(s, e)` takes. `typed`: the type the index gives the name at a span.
fn call(root: &SyntaxNode, (s, e): (usize, usize), path: String, (form, typed): (Form, &Typed)) -> Result<(usize, usize, Change), String> {
    let (name, shift, f) = name_at(root, (s, e), 0, None).ok_or_else(|| "no name there".to_string())?;
    let at = |r: ra_ap_syntax::TextRange| (usize::from(r.start()) + shift, usize::from(r.end()) + shift);
    let parent = name.syntax().parent().ok_or_else(|| "a name with nothing around it".to_string())?;
    if let Some(mc) = ast::MethodCallExpr::cast(parent.clone()) {
        let recv = mc.receiver().ok_or_else(|| "a method call with no receiver".to_string())?;
        // A reference already, by the type the index gives the receiver (a local shadowing a parameter of its name
        // has its own), else by its syntax.
        let reference = || by_value(f.as_ref(), &recv, &|r| typed(at(r))).unwrap_or_else(|| by_reference(f.as_ref(), &recv));
        let prefix = match form {
            Form::Ref if !reference() => "&",
            Form::Mut if !reference() => "&mut ",
            Form::Value => match by_value(f.as_ref(), &recv, &|r| typed(at(r))) {
                Some(true) => "*",
                Some(false) => "",
                None => return Err("its receiver taken by value, called on what the index gives no type for; keep it a method".to_string()),
            },
            Form::None => return Err("an associated function called as a method".to_string()),
            _ => "",
        };
        let args = mc.arg_list().map(|a| {
            let (s, e) = at(a.syntax().text_range());
            (s + 1, e - 1)
        });
        let (s, e) = at(mc.syntax().text_range());
        return Ok((s, e, Change::Call { path, recv: at(recv.syntax().text_range()), prefix, args }));
    }
    // A path naming the method (`T::m`, `Self::m`): the function's path in its place.
    let p = name.syntax().ancestors().filter_map(ast::Path::cast).last().ok_or_else(|| "not a call nor a path".to_string())?;
    let (s, e) = at(p.syntax().text_range());
    Ok((s, e, Change::Text(path)))
}

/// What a lifts' call site's span `(s, e)` of the file names, in `root`, parsed from the file's text from byte `shift`:
/// the name, the `shift` of the text it was found in, and the function in the file holding it (`outer`, once found).
/// A macro call's arguments are tokens to the parser: the ones holding the span are parsed as an expression's, the
/// arguments in parentheses (a tuple of them, or one), and read so in turn, a macro inside them too.
fn name_at(root: &SyntaxNode, (s, e): (usize, usize), shift: usize, outer: Option<ast::Fn>) -> Option<(ast::NameRef, usize, Option<ast::Fn>)> {
    let (rs, re) = (s.checked_sub(shift)?, e.checked_sub(shift)?);
    let found = root.descendants().filter_map(ast::NameRef::cast).find(|n| (usize::from(n.syntax().text_range().start()), usize::from(n.syntax().text_range().end())) == (rs, re));
    if let Some(name) = found {
        let f = outer.or_else(|| name.syntax().ancestors().find_map(ast::Fn::cast));
        return Some((name, shift, f));
    }
    let args = root.descendants().filter(|n| n.kind() == SyntaxKind::TOKEN_TREE && n.parent().is_some_and(|p| p.kind() == SyntaxKind::MACRO_CALL)).find(|n| {
        let r = n.text_range();
        usize::from(r.start()) < rs && re < usize::from(r.end())
    })?;
    let r = args.text_range();
    let (from, to) = (usize::from(r.start()) + 1, usize::from(r.end()) - 1);
    let text = root.text().to_string();
    const HEAD: &str = "fn args() { (";
    let parsed = SourceFile::parse(&format!("{HEAD}{}); }}", text.get(from..to)?), Edition::Edition2024).tree();
    let outer = outer.or_else(|| args.ancestors().find_map(ast::Fn::cast));
    name_at(parsed.syntax(), (s, e), (shift + from).checked_sub(HEAD.len())?, outer)
}

/// The type the index gives the name at a span of the file ([`crate::index::Index::type_of`]).
type Typed<'a> = dyn Fn((usize, usize)) -> Option<String> + 'a;

/// Whether a receiver a method taking its own by value is called on is a reference, read through: `self` by its
/// parameter; a local, a parameter or a field by the type the index gives its name (`typed`, by its range); none for
/// any other (a call's result, a macro's), whose type the index does not give.
fn by_value(f: Option<&ast::Fn>, recv: &ast::Expr, typed: &dyn Fn(ra_ap_syntax::TextRange) -> Option<String>) -> Option<bool> {
    let reference = |name: &ast::NameRef| typed(name.syntax().text_range()).map(|t| t.starts_with('&'));
    match recv {
        ast::Expr::ParenExpr(p) => by_value(f, &p.expr()?, typed),
        ast::Expr::FieldExpr(x) => reference(&x.name_ref()?),
        ast::Expr::PathExpr(p) => {
            let path = p.path()?;
            let seg = path.segment()?;
            if path.qualifier().is_some() {
                // A value a path names outright (a unit variant, a const): passed as it is, unless the index gives
                // its type as a reference.
                return reference(&seg.name_ref()?).or(Some(false));
            }
            if seg.self_token().is_some() {
                return Some(by_reference(f, recv));
            }
            reference(&seg.name_ref()?)
        }
        _ => None,
    }
}

/// Whether a receiver is a reference already: `self` taken by reference, or a parameter of `f`, the function holding
/// it, whose type is one.
fn by_reference(f: Option<&ast::Fn>, recv: &ast::Expr) -> bool {
    let ast::Expr::PathExpr(p) = recv else { return false };
    let Some(seg) = p.path().filter(|p| p.qualifier().is_none()).and_then(|p| p.segment()) else { return false };
    let Some(f) = f else { return false };
    let Some(params) = f.param_list() else { return false };
    if seg.self_token().is_some() || seg.name_ref().is_some_and(|n| n.text() == "self") {
        return params.self_param().is_some_and(|sp| sp.amp_token().is_some());
    }
    let Some(name) = seg.name_ref().map(|n| n.text().to_string()) else { return false };
    params.params().any(|prm| {
        let binds = matches!(prm.pat(), Some(ast::Pat::IdentPat(i)) if i.name().is_some_and(|n| n.text() == name));
        binds && matches!(prm.ty(), Some(ast::Type::RefType(_)))
    })
}

/// Whether `Self` is the first segment of a longer path (`Self::f`), naming the type and nothing built.
/// Whether a name is one a parameter of its text would meet: a binding's, or a path of that name alone; not a field's or
/// a method's after a dot, nor a segment of a longer path.
fn stands_alone(token: &SyntaxToken) -> bool {
    let Some(name) = token.parent() else { return false };
    let Some(ref_) = ast::NameRef::cast(name.clone()) else { return ast::Name::can_cast(name.kind()) };
    match ref_.syntax().parent() {
        Some(seg) if ast::PathSegment::can_cast(seg.kind()) => seg.parent().and_then(ast::Path::cast).is_some_and(|path| {
            path.qualifier().is_none() && !path.syntax().parent().is_some_and(|outer| ast::Path::can_cast(outer.kind()))
        }),
        _ => false,
    }
}

fn heads_a_path(token: &SyntaxToken) -> bool {
    let Some(path) = token.parent_ancestors().find_map(ast::Path::cast) else { return false };
    path.qualifier().is_none() && path.syntax().parent().and_then(ast::Path::cast).is_some_and(|outer| outer.qualifier().as_ref() == Some(&path))
}

/// The changes no other change holds.
fn outermost(list: &[(usize, usize, Change)]) -> Vec<&(usize, usize, Change)> {
    list.iter()
        .filter(|(s, e, _)| !list.iter().any(|(s2, e2, _)| (s2, e2) != (s, e) && s2 <= s && e <= e2 && (s2 < s || e < e2)))
        .collect()
}

#[cfg(test)]
mod tests {
    use ra_ap_syntax::{AstNode, Edition, SourceFile, ast};

    use std::collections::BTreeSet;

    use super::{Change, applied, frame, lifted_out, snake, spliced};

    /// `text` with `frame`'s changes for its impl made, its members lifted as `lifted` says, in order.
    fn framed(text: &str, lifted: &[bool]) -> String {
        let file = SourceFile::parse(text, Edition::Edition2024).tree();
        let imp = file.syntax().descendants().find_map(ast::Impl::cast).unwrap();
        let members: Vec<(ast::AssocItem, bool)> = imp.assoc_item_list().unwrap().assoc_items().zip(lifted.iter().copied()).collect();
        applied(text, frame(text, &imp, &members))
    }

    #[test]
    fn a_lifted_impls_header_and_closing_go_only_where_every_member_is_lifted() {
        // One holding members that stay methods stays whole here: its lifted members leave it once its text is written.
        let two = "impl Hub {\n    pub fn a(&self) {}\n\n    pub fn b(&self) {}\n}\n";
        assert_eq!(framed(two, &[true, false]), two);
        assert_eq!(framed(two, &[false, true]), two);
        assert_eq!(framed(two, &[true, true]), "    pub fn a(&self) {}\n\n    pub fn b(&self) {}\n", "all lifted: both go");
    }

    #[test]
    fn a_lifted_member_beside_members_staying_methods_is_written_after_their_impl() {
        let names = |n: &[(&str, &str)]| -> BTreeSet<(String, String)> { n.iter().map(|&(t, f)| (t.to_string(), f.to_string())).collect() };
        // A trait's impl the traits' pass made, holding a member the lift left one indent out.
        let text = concat!(
            "pub trait AppServe {\n    fn keep(&self) -> u8;\n}\n\nimpl AppServe for Serve {\n    fn keep(&self) -> u8 {\n        1\n    }\n\n",
            "/// Lifted.\npub fn lifted(serve: &Serve) -> u8 {\n    2\n}\n\n    fn also(&self) -> u8 {\n        3\n    }\n}\n"
        );
        let want = concat!(
            "pub trait AppServe {\n    fn keep(&self) -> u8;\n}\n\nimpl AppServe for Serve {\n    fn keep(&self) -> u8 {\n        1\n    }\n\n",
            "    fn also(&self) -> u8 {\n        3\n    }\n}\n\n/// Lifted.\npub fn lifted(serve: &Serve) -> u8 {\n    2\n}\n"
        );
        assert_eq!(lifted_out(text, &names(&[("Serve", "lifted")])), want);
        // First in its impl, and named so in another type's impl, which keeps it.
        let first = "impl Hub {\nfn a(hub: &Hub) {}\n\n    fn b(&self) {}\n}\n\nimpl Other {\n    fn a(&self) {}\n}\n";
        let want = "impl Hub {\n    fn b(&self) {}\n}\n\nfn a(hub: &Hub) {}\n\nimpl Other {\n    fn a(&self) {}\n}\n";
        assert_eq!(lifted_out(first, &names(&[("Hub", "a")])), want);
    }

    #[test]
    fn a_lifted_calls_receiver_and_arguments_stay_for_the_changes_inside_them() {
        let text = "fn f() { x.m(a::b) + y.n() }";
        let at = |s: &str| text.find(s).unwrap();
        let call = |s: &str, path: &str, args: Option<(usize, usize)>| {
            let (start, recv) = (at(s), (at(s), at(s) + 1));
            (start, start + s.len(), Change::Call { path: path.to_string(), recv, prefix: "&", args })
        };
        let list = vec![call("x.m(a::b)", "p::m", Some((at("a::b"), at("a::b") + 4))), call("y.n()", "q::n", Some((text.rfind("()").unwrap() + 1, text.rfind("()").unwrap() + 1)))];
        let edits = spliced(text, &list);
        let arg = (at("a::b"), at("a::b") + 4);
        assert!(edits.iter().all(|&(s, e, _)| e <= arg.0 || arg.1 <= s), "no edit over the argument: {edits:?}");
        assert_eq!(applied(text, edits), "fn f() { p::m(&x, a::b) + q::n(&y) }");
    }

    #[test]
    fn a_types_name_in_snake_case_names_its_parameter() {
        assert_eq!(snake("Hub"), "hub");
        assert_eq!(snake("UserData"), "user_data");
        assert_eq!(snake("Catalogue"), "catalogue");
    }
}
