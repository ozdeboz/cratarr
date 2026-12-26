//! A moved method's reach into its hub (the owner, 2026-12-17, by question): each handle whose moved methods read their
//! hub holds that hub, set where the top builds the handle, under the name the tool's hubs table gives (the handle's
//! crate, the hub's unit, the field); the mover checks the handle has it and never adds one. In a method the receiver
//! step moved ([`crate::receiver`]), a read `self.f` of a hub's private field becomes `self.<hub>.f()`, an accessor the
//! hub gains after its struct (`pub fn f(&self) -> &T`), the field staying private and each accessor listed for the
//! ratchet (its crate, the hub, the field); a public field reads as `self.<hub>.f`. A call `self.m(..)` of a method
//! staying with the hub becomes `self.<hub>.m(..)`, the visibility step widening a private one. A field the handle holds
//! by the same name (its files, an owner's above the hub) reads as the handle's own. A hub with another method of the
//! field's name takes the accessor as `<field>_field`, every read written so (the owner's ruling: [`accessor_named`]);
//! one an earlier move made, as this one writes it, is kept and listed ([`is_accessor`]), where it stays with the hub
//! (one this move takes away, into an owner's trait, is another method of that name). Refused: a write to a hub's
//! field, a call of a hub's method going to another crate, a handle without its hub, both names taken by other methods.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ra_ap_syntax::ast::{HasGenericParams, HasName, HasVisibility};
use ra_ap_syntax::{AstNode, Edition, SourceFile, ast};

use crate::cut::line_end;
use crate::edit::Lines;
use crate::index::Occ;
use crate::paths::occurrences_at;
use crate::receiver::unit_sym;
use crate::tree::Tree;
use crate::units::descriptors;

/// What the move writes for the hubs: each change by file key (bytes of the text as read, and what they become), the
/// fields read through accessors (kept private: the visibility step leaves them), and each accessor made (its hub's
/// crate, the hub, the field).
#[derive(Debug, Default)]
pub struct Accessors {
    pub edits: BTreeMap<String, Vec<(usize, usize, String)>>,
    pub fields: BTreeSet<u32>,
    pub made: Vec<(String, String, String)>,
}

/// A struct's own: its file's key, where it ends, its named fields (name, whether `pub`, type as written), where each
/// named field's type is and its `cfg`s (by its name), and its tuple fields by place (whether `pub`).
pub(crate) struct Struct {
    key: String,
    end: usize,
    pub(crate) fields: Vec<(String, bool, String)>,
    types: BTreeMap<String, (usize, usize)>,
    cfgs: BTreeMap<String, Vec<String>>,
    pub(crate) tuple: Vec<bool>,
}

/// The field a field expression reads on `self` (`self.name`), its name as written; none for one on anything else.
pub(crate) fn self_field(e: &ast::FieldExpr) -> Option<ast::NameRef> {
    let on_self = matches!(e.expr(), Some(ast::Expr::PathExpr(p)) if p.syntax().text() == "self");
    e.name_ref().filter(|_| on_self)
}

/// The struct `sym` names, read from its definition.
pub(crate) fn struct_of(tree: &Tree, sym: u32) -> Result<Struct, String> {
    let name = || tree.index.names[sym as usize].clone();
    let key = tree.def_key(sym).ok_or_else(|| format!("{}: not defined in the tree", name()))?;
    let file = &tree.files[key];
    let (_, n) = tree.index.defs.get(&sym).ok_or_else(|| format!("{}: not defined in the tree", name()))?;
    let o = tree.index.files[&file.path][*n];
    let at = Lines::new(&file.text).offset(o.line, o.col).ok_or_else(|| format!("{}: outside its file", name()))?;
    let syntax = SourceFile::parse(&file.text, Edition::Edition2024).tree();
    let named_here = |s: &ast::Struct| s.name().is_some_and(|n| usize::from(n.syntax().text_range().start()) == at);
    let s = syntax.syntax().descendants().filter_map(ast::Struct::cast).find(named_here);
    let s = s.ok_or_else(|| format!("{}: not a struct", name()))?;
    let fields = s
        .field_list()
        .and_then(|l| match l {
            ast::FieldList::RecordFieldList(r) => Some(r),
            ast::FieldList::TupleFieldList(_) => None,
        })
        .into_iter()
        .flat_map(|r| r.fields())
        .filter_map(|f| {
            let public = f.visibility().is_some_and(|v| v.syntax().text() == "pub");
            Some((f.name()?.text().to_string(), public, f.ty()?.syntax().text().to_string()))
        })
        .collect();
    let types = match s.field_list() {
        Some(ast::FieldList::RecordFieldList(r)) => r
            .fields()
            .filter_map(|f| {
                let r = f.ty()?.syntax().text_range();
                Some((f.name()?.text().to_string(), (usize::from(r.start()), usize::from(r.end()))))
            })
            .collect(),
        _ => BTreeMap::new(),
    };
    // By its text: this syntax reads a `cfg`'s predicate as its own node, with no path.
    let cfg = |a: &ast::Attr| a.syntax().text().to_string().chars().filter(|c| !c.is_whitespace()).collect::<String>().starts_with("#[cfg(");
    let cfgs = match s.field_list() {
        Some(ast::FieldList::RecordFieldList(r)) => r
            .fields()
            .filter_map(|f| Some((f.name()?.text().to_string(), ast::HasAttrs::attrs(&f).filter(cfg).map(|a| a.syntax().text().to_string()).collect())))
            .collect(),
        _ => BTreeMap::new(),
    };
    let tuple = match s.field_list() {
        Some(ast::FieldList::TupleFieldList(t)) => t.fields().map(|f| f.visibility().is_some_and(|v| v.syntax().text() == "pub")).collect(),
        _ => Vec::new(),
    };
    Ok(Struct { key: key.clone(), end: s.syntax().text_range().end().into(), fields, types, cfgs, tuple })
}

/// The tool's hubs table (the handle's crate by its name after the move, the hub's unit, the field holding it): the
/// field, by the handle's crate and the hub's symbol.
fn hubs(tree: &Tree, table: &str) -> Result<HashMap<(usize, u32), String>, String> {
    let mut out = HashMap::new();
    for line in table.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let [krate, unit, field, ..] = line.split('\t').collect::<Vec<_>>()[..] else {
            return Err(format!("hubs: {line}: three columns at least"));
        };
        let k = tree.layout.by_short(krate).ok_or_else(|| format!("hubs: {krate}: no crate of that name"))?;
        out.insert((k, unit_sym(tree, unit).map_err(|e| format!("hubs: {krate}: {e}"))?), field.to_string());
    }
    Ok(out)
}

/// Whether `e` is written: the left of an assignment, or borrowed mutably.
pub(crate) fn written(e: &ast::FieldExpr) -> bool {
    let parent = e.syntax().parent();
    let assigned = parent.clone().and_then(ast::BinExpr::cast).is_some_and(|b| {
        matches!(b.op_kind(), Some(ast::BinaryOp::Assignment { .. })) && b.lhs().is_some_and(|l| l.syntax() == e.syntax())
    });
    assigned || parent.and_then(ast::RefExpr::cast).is_some_and(|r| r.mut_token().is_some())
}

/// Whether `e` is `self`.
fn is_self(e: Option<ast::Expr>) -> bool {
    matches!(e, Some(ast::Expr::PathExpr(p)) if p.syntax().text() == "self")
}

/// The changes reaching each moved method's hub (`moved`: the receiver step's impls, [`crate::receiver::Receivers`];
/// `table`: the tool's hubs table), and the accessors the hubs gain, with those the lifted methods read (`lifted`: each
/// type's fields and their types, [`crate::lifts`]).
pub fn plan(
    tree: &Tree,
    table: &str,
    moved: &[(String, usize, u32, u32)],
    lifted: &BTreeMap<u32, BTreeMap<String, String>>,
    copies: &mut crate::edit::Copies,
) -> Result<Accessors, String> {
    let hubs = hubs(tree, table)?;
    let mut out = Accessors::default();
    let mut names = Names::default();
    // Each hub's accessors to make: the field and its type, by name.
    let mut wanted: BTreeMap<u32, BTreeMap<String, String>> = BTreeMap::new();
    for (key, start, hub, handle) in moved {
        let file = &tree.files[key];
        let syntax = SourceFile::parse(&file.text, Edition::Edition2024).tree();
        let imp = syntax.syntax().descendants().filter_map(ast::Impl::cast).find(|i| usize::from(i.syntax().text_range().start()) == *start);
        let Some(list) = imp.and_then(|i| i.assoc_item_list()) else { continue };
        let (lines, at) = (Lines::new(&file.text), occurrences_at(tree, file));
        let (hub_struct, own) = (struct_of(tree, *hub)?, struct_of(tree, *handle)?);
        let hub_ds = descriptors(&tree.index.names[*hub as usize]).unwrap_or_default().to_string();
        let hub_name = hub_ds.trim_end_matches('#').rsplit('/').next().unwrap_or_default().to_string();
        let handle_name = descriptors(&tree.index.names[*handle as usize]).unwrap_or_default().trim_end_matches('#').rsplit('/').next().unwrap_or_default().to_string();
        let said = |at: usize, what: String| {
            let short = &tree.layout.crates[file.to].short;
            format!("{}: line {}: a method going to {short}'s handle ({handle_name}) {what}", file.path, lines.line_of(at) + 1)
        };
        // The field holding the hub on the handle: as the table names it, and the handle has it.
        let holder = |at: usize| -> Result<String, String> {
            let field = hubs.get(&(file.to, *hub)).ok_or_else(|| said(at, format!("reads its hub {hub_name}: the tool's hubs table names no field holding it")))?;
            if own.fields.iter().any(|(n, ..)| n == field) {
                Ok(field.clone())
            } else {
                Err(said(at, format!("reads its hub {hub_name}: the handle has no field {field} (the hub is set on it before the move)")))
            }
        };
        let sym_at = |n: &ast::NameRef| at.get(&(n.syntax().text_range().start().into(), n.syntax().text_range().end().into())).copied();
        let edits = out.edits.entry(key.clone()).or_default();
        for node in list.syntax().descendants().filter(|n| file.holds(n.text_range().start().into())) {
            let begin = usize::from(node.text_range().start());
            if let Some(e) = ast::FieldExpr::cast(node.clone()).filter(|e| is_self(e.expr())) {
                let (Some(name), Some(sym)) = (e.name_ref(), e.name_ref().as_ref().and_then(sym_at)) else { continue };
                let f = name.text().to_string();
                if descriptors(&tree.index.names[sym as usize]) != Some(&format!("{hub_ds}{f}.")) || own.fields.iter().any(|(n, ..)| *n == f) {
                    continue;
                }
                if written(&e) {
                    return Err(said(begin, format!("writes its hub's field {f}: not built yet")));
                }
                let holder = holder(begin)?;
                let (_, public, ty) = hub_struct.fields.iter().find(|(n, ..)| *n == f).ok_or_else(|| said(begin, format!("reads {f}, not a named field of {hub_name}")))?;
                let r = e.syntax().text_range();
                if *public {
                    edits.push((r.start().into(), r.end().into(), format!("self.{holder}.{f}")));
                } else {
                    let (accessor, _) = names.of(tree, *hub, &f, ty)?;
                    edits.push((r.start().into(), r.end().into(), format!("self.{holder}.{accessor}()")));
                    wanted.entry(*hub).or_default().insert(f, ty.clone());
                    out.fields.insert(sym);
                }
            } else if let Some(c) = ast::MethodCallExpr::cast(node).filter(|c| is_self(c.receiver())) {
                let Some(sym) = c.name_ref().as_ref().and_then(sym_at) else { continue };
                let package = tree.index.sym(*hub).map(|s| s.package.clone());
                let of_hub = tree.index.names[sym as usize].contains(&format!("impl#[{hub_name}]")) && tree.index.sym(sym).map(|s| s.package.clone()) == package;
                let goes = tree.crate_after(sym);
                if !of_hub || goes == Some(file.to) {
                    continue;
                }
                if goes != tree.crate_before(sym) {
                    return Err(said(begin, format!("calls {}, going to another crate: not built yet", c.name_ref().map(|n| n.to_string()).unwrap_or_default())));
                }
                let Some(receiver) = c.receiver() else { continue };
                let r = receiver.syntax().text_range();
                edits.push((r.start().into(), r.end().into(), format!("self.{}", holder(begin)?)));
            }
        }
    }
    // A hub's private field read from another crate after the move by code no handle holds (a moved free fn, a moved
    // test): read through an accessor too, the field staying private (the owner's ruling, 2026-12-17); census 1's
    // `cat.catalogue_file` in a test the discography's tests took.
    // The hubs: the hubs table's, the handles' (`moved`) and those whose fields the lifted and trait methods read.
    let hub_syms: BTreeSet<u32> = hubs.keys().map(|&(_, h)| h).chain(moved.iter().map(|m| m.2)).chain(lifted.keys().copied()).collect();
    for (hub, fields) in read_from_afar(tree, &hub_syms)? {
        for (f, (sym, ty)) in fields {
            wanted.entry(hub).or_default().entry(f).or_insert(ty);
            out.fields.insert(sym);
        }
    }
    // The fields lifted methods read: each accessor made once, with the handles'.
    for (hub, fields) in lifted {
        wanted.entry(*hub).or_default().extend(fields.iter().map(|(f, ty)| (f.clone(), ty.clone())));
    }
    for (hub, fields) in wanted {
        let s = struct_of(tree, hub)?;
        let ds = descriptors(&tree.index.names[hub as usize]).unwrap_or_default().to_string();
        let name = ds.trim_end_matches('#').rsplit('/').next().unwrap_or_default().to_string();
        let mut block = format!("\nimpl {name} {{\n");
        let mut written = 0;
        for (f, ty) in &fields {
            let krate = tree.crate_after(hub).map(|k| tree.layout.crates[k].short.clone()).unwrap_or_default();
            // An accessor an earlier move made is kept where it is, and listed as made.
            let (accessor, there) = names.of(tree, hub, f, ty)?;
            if there {
                out.made.push((krate, name.clone(), f.clone()));
                continue;
            }
            // A number, a bool or a char is handed out by value, every read taking the value compiling as it did; by
            // reference where code borrows it (`&x.f`: a getter's `&self.f` returns the borrow, of no temporary).
            let copied = by_value(ty) && !lent(tree, hub, f);
            // Its field's type as the move writes it: its paths change as the field's do.
            let ty = s.types.get(f).map_or_else(|| ty.clone(), |&(a, b)| copies.mark(&s.key, a, b));
            let amp = if copied { "" } else { "&" };
            let gap = if written == 0 { "" } else { "\n" };
            written += 1;
            // Its field's `cfg`s: where one is off, the field is not there.
            let cfg: String = s.cfgs.get(f).into_iter().flatten().map(|a| format!("    {a}\n")).collect();
            block.push_str(&format!(
                "{gap}    /// Its `{f}`, read by a handle's method (an accessor the move made).\n{cfg}    pub fn {accessor}(&self) -> {amp}{ty} {{\n        {amp}self.{f}\n    }}\n"
            ));
            out.made.push((krate, name.clone(), f.clone()));
        }
        if written == 0 {
            continue;
        }
        block.push_str("}\n");
        let at = line_end(&tree.files[&s.key].text, s.end);
        out.edits.entry(s.key).or_default().push((at, at, block));
    }
    Ok(out)
}

/// The name a hub's accessor of `field` takes, and whether the hub has it already as the move writes one: the field's
/// own, else `<field>_field` where the hub has a method of the field's name that is not its accessor (the owner's
/// ruling); none where another method has that name too. `has`: of a name, none where the hub has no method of it, else
/// whether that method is the accessor.
fn accessor_named(field: &str, has: impl Fn(&str) -> Option<bool>) -> Option<(String, bool)> {
    for name in [field.to_string(), format!("{field}_field")] {
        match has(&name) {
            None => return Some((name, false)),
            Some(true) => return Some((name, true)),
            Some(false) => {}
        }
    }
    None
}

/// The name of `hub`'s accessor of `field` (its type `ty`), and whether the hub has it already ([`accessor_named`]):
/// each name's method read from the index, in an inherent impl of the hub in its package, the accessor only where it
/// stays in the hub's crate.
fn accessor_name(tree: &Tree, hub: u32, field: &str, ty: &str) -> Result<(String, bool), String> {
    let ds = descriptors(&tree.index.names[hub as usize]).unwrap_or_default().to_string();
    let name = ds.trim_end_matches('#').rsplit('/').next().unwrap_or_default().to_string();
    let package = format!(" {} ", tree.index.sym(hub).map(|s| s.package.clone()).unwrap_or_default());
    let has = |candidate: &str| {
        let taken = format!("impl#[{name}]{candidate}().");
        let i = tree.index.names.iter().position(|x| x.contains(&taken) && x.contains(&package))?;
        let sym = u32::try_from(i).ok()?;
        let stays = tree.crate_after(sym) == tree.crate_before(sym);
        Some(stays && tree.def_key(sym).is_some_and(|k| has_accessor(&tree.files[k].text, &name, candidate, field, ty)))
    };
    accessor_named(field, has).ok_or_else(|| {
        let path = tree.def_key(hub).map(|k| tree.files[k].path.clone()).unwrap_or_default();
        format!("{path}: {name} has methods {field} and {field}_field already: its accessor is not built yet")
    })
}

/// Changes by file key: bytes of the text as read, and what they become.
pub type Changes = BTreeMap<String, Vec<(usize, usize, String)>>;

/// Each read of a hub's field kept private behind its accessor (`kept`: the fields the stages read so), from code in
/// another crate after the move that no stage wrote (`written`: their changes' bytes, by file key), as the moved free
/// code's reads are: the field's name becomes its accessor's call, `x.f` → `x.f()`, through whatever receiver. A write
/// to one, or a `&mut` borrow of it, is refused: the accessor lends it shared.
pub fn reads_outside(tree: &Tree, kept: &BTreeSet<u32>, written: &BTreeMap<String, Vec<(usize, usize)>>) -> Result<Changes, String> {
    let mut out = Changes::new();
    if kept.is_empty() {
        return Ok(out);
    }
    let by_name: HashMap<&str, u32> = tree.index.names.iter().enumerate().map(|(i, n)| (n.as_str(), i as u32)).collect();
    let (mut names, mut structs, mut refused) = (Names::default(), HashMap::<u32, Struct>::new(), Vec::new());
    for (key, file) in tree.files.iter().filter(|(key, _)| !tree.gone.contains(*key)) {
        let lines = Lines::new(&file.text);
        let mut parsed = None;
        for o in tree.occurrences(file).iter().filter(|o| !o.def && kept.contains(&o.sym)) {
            let (Some(before), Some(after)) = (tree.crate_before(o.sym), tree.crate_after(o.sym)) else { continue };
            let moved = file.to != file.krate || before != after;
            if !moved || (file.lib && after == file.to) {
                continue;
            }
            let Some(start) = lines.offset(o.line, o.col) else { continue };
            let field: String = file.text[start..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            let end = start + field.len();
            if written.get(key).is_some_and(|w| w.iter().any(|&(s, e)| s <= start && end <= e)) {
                continue;
            }
            let symbol = &tree.index.names[o.sym as usize];
            let Some(hub) = symbol.strip_suffix(&format!("{field}.")).and_then(|h| by_name.get(h).copied()) else { continue };
            let root = parsed.get_or_insert_with(|| SourceFile::parse(&file.text, Edition::Edition2024).tree());
            let token = root.syntax().token_at_offset(ra_ap_syntax::TextSize::from(start as u32)).right_biased();
            // The field's own expression, or the macro call's tokens it sits in (a macro's arguments are tokens to the
            // syntax tree, not expressions: `tokio::select!`'s arms, `vec![…]`), whichever is nearer.
            let near = token.and_then(|t| {
                t.parent_ancestors().find_map(|n| match ast::FieldExpr::cast(n.clone()) {
                    Some(e) => Some(Ok(e)),
                    None => ast::TokenTree::can_cast(n.kind()).then_some(Err(())),
                })
            });
            let (assigned, borrowed) = match near {
                Some(Ok(e)) => (
                    e.syntax().parent().and_then(ast::BinExpr::cast).is_some_and(|b| {
                        b.op_kind().is_some_and(|k| matches!(k, ast::BinaryOp::Assignment { .. })) && b.lhs().is_some_and(|l| l.syntax() == e.syntax())
                    }),
                    e.syntax().parent().and_then(ast::RefExpr::cast).is_some_and(|r| r.mut_token().is_some()),
                ),
                Some(Err(())) => match in_tokens(&file.text, start, end) {
                    Some(how) => how,
                    None => {
                        let line = lines.line_of(start) + 1;
                        refused.push(format!("{}: line {line}: names the hub's field {field} in a macro's call, not as a read `x.{field}`; not built yet", file.path));
                        continue;
                    }
                },
                None => continue,
            };
            if assigned || borrowed {
                let line = lines.line_of(start) + 1;
                refused.push(format!("{}: line {line}: writes the hub's field {field}, kept private behind its accessor; not built yet", file.path));
                continue;
            }
            let st = match structs.entry(hub) {
                std::collections::hash_map::Entry::Occupied(o) => o.into_mut(),
                std::collections::hash_map::Entry::Vacant(v) => v.insert(struct_of(tree, hub)?),
            };
            let Some(ty) = st.fields.iter().find(|f| f.0 == field).map(|f| f.2.clone()) else { continue };
            let (accessor, _) = names.of(tree, hub, &field, &ty)?;
            out.entry(key.clone()).or_default().push((start, end, format!("{accessor}()")));
        }
    }
    if !refused.is_empty() {
        return Err(refused.join("\n"));
    }
    Ok(out)
}

/// What [`read_from_afar`] finds: by hub, each private field read from afar by name, its symbol and its type.
type Afar = BTreeMap<u32, BTreeMap<String, (u32, String)>>;

/// The private named fields of hubs (`hubs`: the structs the move makes accessors on) some file reads from another
/// crate than the field's after the move (a read that cannot compile as it is): by struct, each field's symbol and
/// type. A field's symbol is its struct's and its name (`…/Catalogue#catalogue_file.`); each is read once.
fn read_from_afar(tree: &Tree, hubs: &BTreeSet<u32>) -> Result<Afar, String> {
    let by_name: HashMap<&str, u32> = tree.index.names.iter().enumerate().map(|(i, n)| (n.as_str(), i as u32)).collect();
    let mut structs: HashMap<u32, Option<Struct>> = HashMap::new();
    let mut out = Afar::new();
    for file in tree.files.iter().filter(|(key, _)| !tree.gone.contains(*key)).map(|(_, f)| f) {
        for o in tree.occurrences(file).iter().filter(|o| !o.def) {
            if tree.crate_after(o.sym).is_none_or(|k| k == file.to) {
                continue;
            }
            let name = &tree.index.names[o.sym as usize];
            let Some(field) = name.strip_suffix('.').filter(|n| !n.ends_with(')')) else { continue };
            let Some(hash) = field.rfind('#') else { continue };
            let (owner, f) = (&field[..=hash], &field[hash + 1..]);
            // A hub's alone: another struct's field read so is widened by the visibility step, as a
            // read moving its value out (`r.url.map(|u| u.resource)`) can be through no accessor lending it.
            let Some(&owner_sym) = by_name.get(owner).filter(|s| hubs.contains(s)) else { continue };
            // Not a struct (an enum's variant, a union): none of this step's.
            let st = structs.entry(owner_sym).or_insert_with(|| struct_of(tree, owner_sym).ok());
            let Some((_, _, ty)) = st.as_ref().and_then(|s| s.fields.iter().find(|(n, public, _)| n == f && !public)) else { continue };
            out.entry(owner_sym).or_default().insert(f.to_string(), (o.sym, ty.clone()));
        }
    }
    Ok(out)
}

/// A field's use among a macro call's tokens (`text[start..end]`, its name), told by the tokens around it: a read is
/// `x.f` with no `(` after (a call is a method's); then whether it is assigned (`x.f = …`, `x.f += …`, not `==` or `=>`)
/// and whether it is lent mutably (`&mut x.f`, the receiver a path of names and dots). `None`: not `x.f` at all.
fn in_tokens(text: &str, start: usize, end: usize) -> Option<(bool, bool)> {
    let before = text[..start].trim_end();
    let receiver = before.strip_suffix('.')?;
    let after = text[end..].trim_start();
    if after.starts_with('(') {
        return None;
    }
    let assigned = (after.starts_with('=') && !after.starts_with("==") && !after.starts_with("=>"))
        || ["+=", "-=", "*=", "/=", "%=", "^=", "&=", "|=", "<<=", ">>="].iter().any(|op| after.starts_with(op));
    let head = receiver.trim_end().trim_end_matches(|c: char| c.is_alphanumeric() || c == '_' || c == '.' || c == ':');
    let borrowed = head.trim_end().strip_suffix("mut").is_some_and(|b| b.trim_end().ends_with('&'));
    Some((assigned, borrowed))
}

/// The hubs' accessors' names, each read once ([`accessor_name`]): by the hub and the field. Each step writing a read
/// of a hub's private field (the handles', the lifts', the traits') names the accessor so.
#[derive(Default)]
pub(crate) struct Names(HashMap<(u32, String), (String, bool)>);

impl Names {
    /// The name of `hub`'s accessor of `field` (its type `ty`), and whether the hub has it already.
    pub(crate) fn of(&mut self, tree: &Tree, hub: u32, field: &str, ty: &str) -> Result<(String, bool), String> {
        let key = (hub, field.to_string());
        if let Some(named) = self.0.get(&key) {
            return Ok(named.clone());
        }
        let named = accessor_name(tree, hub, field, ty)?;
        self.0.insert(key, named.clone());
        Ok(named)
    }
}

/// Whether a file's text holds, in an inherent impl of `hub`, the accessor the move writes for `field` under `name`
/// ([`is_accessor`]).
fn has_accessor(text: &str, hub: &str, name: &str, field: &str, ty: &str) -> bool {
    let file = SourceFile::parse(text, Edition::Edition2024).tree();
    let of_hub = |imp: &ast::Impl| {
        imp.trait_().is_none()
            && matches!(imp.self_ty(), Some(ast::Type::PathType(p)) if p.path().and_then(|p| p.segment()?.name_ref()).is_some_and(|n| n.text() == hub))
    };
    let impls = file.syntax().descendants().filter_map(ast::Impl::cast).filter(of_hub);
    let mut fns = impls.flat_map(|imp| imp.assoc_item_list().into_iter().flat_map(|l| l.assoc_items()));
    fns.any(|m| matches!(m, ast::AssocItem::Fn(f) if is_accessor(&f, name, field, ty)))
}

/// Whether code borrows a hub's field shared (`&x.f`, the field's expression under a `&`): its accessor then lends
/// it, as `&x.f()` would borrow a temporary of a value handed out. Every file the index names it in is read.
fn lent(tree: &Tree, hub: u32, field: &str) -> bool {
    let name = format!("{}{field}.", tree.index.names[hub as usize]);
    let Some(sym) = tree.index.names.iter().position(|n| *n == name) else { return false };
    let sym = sym as u32;
    tree.index.files.iter().any(|(path, occs)| {
        let at: Vec<&Occ> = occs.iter().filter(|o| !o.def && o.sym == sym).collect();
        let Some(text) = (!at.is_empty()).then(|| tree.files.values().find(|f| f.path == *path).map(|f| f.text.clone())).flatten() else {
            return false;
        };
        let lines = Lines::new(&text);
        let root = SourceFile::parse(&text, Edition::Edition2024).tree();
        at.iter().filter_map(|o| lines.offset(o.line, o.col)).any(|start| {
            let token = root.syntax().token_at_offset(ra_ap_syntax::TextSize::from(start as u32)).right_biased();
            let expr = token.and_then(|t| t.parent_ancestors().find_map(ast::FieldExpr::cast));
            expr.and_then(|e| e.syntax().parent()).and_then(ast::RefExpr::cast).is_some_and(|r| r.mut_token().is_none())
        })
    })
}

/// Whether a field's type is one its accessor hands out by value: a number, a bool, a char (each `Copy`, and as cheap as
/// a reference). Read through `&u32`, `x.count().min(9)` would be `Ord::min` of two references.
fn by_value(ty: &str) -> bool {
    matches!(
        ty.trim(),
        "bool" | "char" | "u8" | "u16" | "u32" | "u64" | "u128" | "usize" | "i8" | "i16" | "i32" | "i64" | "i128" | "isize" | "f32" | "f64"
    )
}

/// Whether a method is the accessor the move writes under `name` for `field` of type `ty`: `fn name(&self) -> &ty {
/// &self.field }`, or `fn name(&self) -> ty { self.field }` for a type handed out by value ([`by_value`]) (either form
/// for such a type: an earlier move wrote it by reference), its spacing aside.
fn is_accessor(f: &ast::Fn, name: &str, field: &str, ty: &str) -> bool {
    let bare = |s: String| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    let Some(params) = f.param_list() else { return false };
    let receiver = params.self_param().is_some_and(|p| bare(p.syntax().text().to_string()) == "&self") && params.params().next().is_none();
    // By reference, or by value for a type handed out so: an earlier move's by-reference one is its accessor too.
    let forms: &[&str] = if by_value(ty) { &["", "&"] } else { &["&"] };
    let returned = f.ret_type().and_then(|r| r.ty()).map(|r| bare(r.syntax().text().to_string()));
    let tail = f.body().and_then(|b| b.stmt_list()).filter(|l| l.statements().next().is_none()).and_then(|l| l.tail_expr());
    let tail = tail.map(|e| bare(e.syntax().text().to_string()));
    let shaped = forms.iter().any(|amp| {
        returned.as_deref() == Some(bare(format!("{amp}{ty}")).as_str()) && tail.as_deref() == Some(format!("{amp}self.{field}").as_str())
    });
    f.name().is_some_and(|n| n.text() == name) && f.generic_param_list().is_none() && receiver && shaped
}

#[cfg(test)]
mod tests {
    /// A field among a macro's tokens: a read, a write or a mutable loan, told by the tokens around it; a call is no read.
    #[test]
    fn a_field_among_a_macros_tokens_is_told_by_its_neighbours() {
        let at = |text: &str| {
            let start = text.find("poke").unwrap();
            super::in_tokens(text, start, start + 4)
        };
        assert_eq!(at("select! { _ = cat.poke.notified() => 1 }"), Some((false, false)), "a read, a method of it called");
        assert_eq!(at("m!(cat.poke = x)"), Some((true, false)), "assigned");
        assert_eq!(at("m!(cat.poke += 1)"), Some((true, false)), "assigned by an operator");
        assert_eq!(at("m!(cat.poke == x)"), Some((false, false)), "compared, not assigned");
        assert_eq!(at("m!(&mut self.cat.poke)"), Some((false, true)), "lent mutably");
        assert_eq!(at("m!(&self.cat.poke)"), Some((false, false)), "lent shared");
        assert_eq!(at("m!(cat.poke())"), None, "a method's call");
        assert_eq!(at("m!(Cat { poke: x })"), None, "not `x.poke`");
    }

    use ra_ap_syntax::{AstNode, Edition, SourceFile, ast};

    use super::{accessor_named, is_accessor};

    fn first_fn(text: &str) -> ast::Fn {
        SourceFile::parse(text, Edition::Edition2024).tree().syntax().descendants().find_map(ast::Fn::cast).unwrap()
    }

    #[test]
    fn a_method_of_the_fields_name_is_its_accessor_only_as_the_move_writes_one() {
        let made = "impl Cat {\n    /// Its `file`, read by a handle's method (an accessor the move made).\n    pub fn file(&self) -> &Option<PathBuf> {\n        &self.file\n    }\n}\n";
        assert!(is_accessor(&first_fn(made), "file", "file", "Option<PathBuf>"), "the one B0 made");
        let spaced = "impl Cat { fn file(&self) -> & Option< PathBuf > { &self.file } }";
        assert!(is_accessor(&first_fn(spaced), "file", "file", "Option<PathBuf>"), "spaced");
        let renamed = "impl Cat { pub fn file_field(&self) -> &Option<PathBuf> { &self.file } }";
        assert!(is_accessor(&first_fn(renamed), "file_field", "file", "Option<PathBuf>"), "under the other name");
        assert!(!is_accessor(&first_fn(renamed), "file", "file", "Option<PathBuf>"), "named otherwise");
        for other in [
            "impl Cat { pub fn file(&self) -> &Option<PathBuf> { &self.other } }",
            "impl Cat { pub fn file(&self) -> Option<PathBuf> { self.file.clone() } }",
            "impl Cat { pub fn file(&mut self) -> &Option<PathBuf> { &self.file } }",
            "impl Cat { pub fn file(&self, n: usize) -> &Option<PathBuf> { &self.file } }",
            "impl Cat { pub fn file(&self) -> &Option<String> { &self.file } }",
            "impl Cat { pub fn file(&self) -> &Option<PathBuf> { log(); &self.file } }",
            "impl Cat { pub fn file<T>(&self) -> &Option<PathBuf> { &self.file } }",
        ] {
            assert!(!is_accessor(&first_fn(other), "file", "file", "Option<PathBuf>"), "{other}");
        }
    }

    /// Of a name, whether the hub's method of it is the accessor; none where it has no method of it.
    fn methods(list: &[(&str, bool)], name: &str) -> Option<bool> {
        list.iter().find(|(m, _)| *m == name).map(|&(_, accessor)| accessor)
    }

    #[test]
    fn an_accessor_takes_the_fields_name_else_field_field_where_another_method_has_it() {
        let named = |field: &str, list: &[(&str, bool)]| accessor_named(field, |n| methods(list, n));
        assert_eq!(named("told", &[]), Some(("told".to_string(), false)), "no method of its name");
        assert_eq!(named("told", &[("told", true)]), Some(("told".to_string(), true)), "one an earlier move made");
        assert_eq!(named("told", &[("told", false)]), Some(("told_field".to_string(), false)), "a method of its name");
        let made = [("told", false), ("told_field", true)];
        assert_eq!(named("told", &made), Some(("told_field".to_string(), true)), "one an earlier move made under it");
        assert_eq!(named("told", &[("told", false), ("told_field", false)]), None, "both names taken");
    }
}
