//! A feature's entry naming another of the tree's crates (`x/f`, `x?/f`, `dep:x`) that is all its crate names of
//! that crate after the move goes, with the line it needs ([`outside::apply`] keeps that line for this): no code of
//! its crate reads it (a forward, written for the crates above), so the edge was the forward's alone. What it turned on
//! stays on in every build of the tree's crates, their libraries' and their tests' ([`build`]): when one would lose a
//! feature by it (on before, of a package still in that build), each crate turning on the forwarding feature turns on
//! what it forwarded itself, in the same place ([`mirror`]): a line's features (a dev line made where there is none),
//! a feature's entries. A place that would need a library line its crate lacks lapses, reported: no line is added
//! for a turn-on alone, and a crate there still reading the package under its feature forwards it through its own
//! line. A loss of what the forward turned on that the places leave lapses so too; any other loss is refused. A line an
//! outside crate's forward keeps stays, reported, as before.
//!
//! What turned a feature on that the move makes needless ([`outside::Held`]: a dev line with features, an entry
//! turning on a line's feature) is settled after, against the builds before the move ([`keep_turned_on`]): each goes
//! unless a build would lose by its going a feature it had before, of a package still in that build. A dev line goes
//! all the same where its crate no longer lists its package in its library (cargo denies a line no code uses); each
//! loss left is reported. Last, what a crate's own code needs and nothing left turns on, it turns on itself ([`meet`]).

use std::collections::{BTreeSet, HashMap};

use toml_edit::{DocumentMut, Item, TableLike};

use crate::outside::{self, Line, Needs, TurnedOn};

/// A manifest's line: its table, its key, its package (a renamed line's own), and the line.
type Listed = (Vec<String>, String, String, Item);

/// What one build turns on: the packages in it, and each package's features on (the tree's crates' followed through
/// their entries; an outside crate's as named).
#[derive(Debug, Default)]
struct Build {
    packages: BTreeSet<String>,
    on: BTreeSet<(String, String)>,
}

/// A manifest's lines in its library tables, and (`dev`) in its dev tables too, under any target.
fn lines(doc: &DocumentMut, dev: bool) -> Vec<Listed> {
    let names: &[&str] = if dev { &["dependencies", "dev-dependencies"] } else { &["dependencies"] };
    let mut out = Vec::new();
    let mut read = |table: Vec<String>, t: &dyn TableLike| {
        for (key, item) in t.iter() {
            let package = item.get("package").and_then(Item::as_str).unwrap_or(key).to_string();
            out.push((table.clone(), key.to_string(), package, item.clone()));
        }
    };
    for name in names {
        if let Some(t) = doc.get(name).and_then(Item::as_table_like) {
            read(vec![name.to_string()], t);
        }
    }
    if let Some(targets) = doc.get("target").and_then(Item::as_table_like) {
        for (cfg, t) in targets.iter() {
            for name in names {
                if let Some(t) = t.get(name).and_then(Item::as_table_like) {
                    read(vec!["target".to_string(), cfg.to_string(), name.to_string()], t);
                }
            }
        }
    }
    out
}

fn has_feature(doc: &DocumentMut, f: &str) -> bool {
    doc.get("features").and_then(|t| t.get(f)).is_some()
}

/// What a build of the crate numbered `top` turns on: its library's, or (`tests`) its tests' (its dev lines too). A
/// crate in the build brings its lines that are not optional, each with its features and, unless it says not, its
/// package's default; a feature on brings its entries: `dep:k` the optional line k, `k/f` the line k and its feature f,
/// `k?/f` the feature f of a line k in the build already, a plain `g` its package's own g.
fn build(docs: &[DocumentMut], packages: &[String], number: &HashMap<&str, usize>, top: usize, tests: bool) -> Build {
    build_with(docs, packages, number, top, tests, None)
}

/// As [`build`], the crate's own feature `with` on.
fn build_with(docs: &[DocumentMut], packages: &[String], number: &HashMap<&str, usize>, top: usize, tests: bool, with: Option<&str>) -> Build {
    let listed: Vec<Vec<Listed>> = docs.iter().enumerate().map(|(x, d)| lines(d, tests && x == top)).collect();
    let mut b = Build::default();
    b.packages.insert(packages[top].clone());
    b.on.extend(with.map(|f| (packages[top].clone(), f.to_string())));
    let mut crates = BTreeSet::from([top]);
    let mut enabled: BTreeSet<(usize, usize)> = BTreeSet::new();
    loop {
        let size = (b.packages.len(), b.on.len(), enabled.len());
        let mut enable: Vec<(usize, usize)> = Vec::new();
        let mut turn: Vec<(String, String)> = Vec::new();
        for &x in &crates {
            enable.extend(listed[x].iter().enumerate().filter(|(_, l)| !outside::optional(&l.3)).map(|(i, _)| (x, i)));
        }
        for (package, f) in &b.on {
            let Some(&x) = number.get(package.as_str()) else { continue };
            let find = |k: &str| listed[x].iter().position(|l| l.1 == k);
            for e in outside::entries(&docs[x], f) {
                if let Some(k) = e.strip_prefix("dep:") {
                    enable.extend(find(k).map(|i| (x, i)));
                } else if let Some((k, g)) = e.split_once('/') {
                    let Some(i) = find(k.trim_end_matches('?')) else { continue };
                    if !k.ends_with('?') || enabled.contains(&(x, i)) {
                        enable.push((x, i));
                        turn.push((listed[x][i].2.clone(), g.to_string()));
                    }
                } else {
                    turn.push((package.clone(), e));
                }
            }
        }
        for (x, i) in enable {
            if !enabled.insert((x, i)) {
                continue;
            }
            let (_, _, package, item) = &listed[x][i];
            b.packages.insert(package.clone());
            crates.extend(number.get(package.as_str()));
            turn.extend(outside::feature_list(item).into_iter().map(|f| (package.clone(), f)));
            if item.get("default-features").and_then(Item::as_bool) != Some(false) {
                turn.push((package.clone(), "default".to_string()));
            }
        }
        b.on.extend(turn);
        if size == (b.packages.len(), b.on.len(), enabled.len()) {
            break;
        }
    }
    // A crate of the tree's `default` is nothing when it has no such feature.
    b.on.retain(|(p, f)| f != "default" || number.get(p.as_str()).is_none_or(|&n| has_feature(&docs[n], f)));
    b
}

/// Every build of the tree's crates: each crate's library's, then its tests'.
fn builds(docs: &[DocumentMut], packages: &[String], number: &HashMap<&str, usize>) -> Vec<Build> {
    (0..docs.len()).flat_map(|n| [false, true].map(|tests| build(docs, packages, number, n, tests))).collect()
}

/// A build's loss: the build's place in [`builds`] (a crate's library, then its tests), a package, and its feature.
type Loss = (usize, String, String);

/// What the builds lose from `before` to `after`: a feature on before and not after, of a package still in the build.
fn lost(before: &[Build], after: &[Build]) -> BTreeSet<Loss> {
    let mut out = BTreeSet::new();
    for (i, (b, a)) in before.iter().zip(after).enumerate() {
        let gone = b.on.difference(&a.on).filter(|(p, _)| a.packages.contains(p));
        out.extend(gone.map(|(p, f)| (i, p.clone(), f.clone())));
    }
    out
}

/// A loss, as its build would have it: `<crate>'s tests would lose <package>'s feature <feature>`.
fn said(shorts: &[String], (i, p, f): &Loss) -> String {
    let whose = if i % 2 == 0 { "library" } else { "tests" };
    format!("{}'s {whose} would lose {p}'s feature {f}", shorts[i / 2])
}

/// What the builds lose from `before` to `after` ([`lost`]), said.
fn losses(shorts: &[String], before: &[Build], after: &[Build]) -> Vec<String> {
    lost(before, after).iter().map(|l| said(shorts, l)).collect()
}

/// The features of a manifest that turn on its feature `y` through their plain entries, with `y`.
fn reaching(doc: &DocumentMut, y: &str) -> BTreeSet<String> {
    let features: Vec<(String, Vec<String>)> = match doc.get("features").and_then(Item::as_table_like) {
        Some(t) => t.iter().map(|(k, _)| (k.to_string(), outside::entries(doc, k))).collect(),
        None => Vec::new(),
    };
    let mut out = BTreeSet::from([y.to_string()]);
    loop {
        let plain = |e: &String| !e.contains('/') && !e.starts_with("dep:") && out.contains(e);
        let more: Vec<String> = features
            .iter()
            .filter(|(k, es)| !out.contains(k) && es.iter().any(plain))
            .map(|(k, _)| k.clone())
            .collect();
        if more.is_empty() {
            return out;
        }
        out.extend(more);
    }
}

/// Turns on `x`, the feature of the package `p` (`weak`: only when p is in the build already), in a crate wherever it
/// turns on one of `reach`, features of the package `c`: a line for c with one of them brings `x` to the crate's line
/// for p in the same table (a dev line made where there is none; a library line never: it lapses, reported), and a
/// feature's entry `c/w` brings `p/x` to that feature (where the crate lists p in a library table, as an entry needs;
/// else it lapses, reported).
fn mirror(
    doc: &mut DocumentMut,
    short: &str,
    c: &str,
    reach: &BTreeSet<String>,
    (p, x, weak): (&str, &str, bool),
    report: &mut Vec<String>,
) -> Result<(), String> {
    let all = lines(doc, true);
    let turns = |item: &Item| {
        outside::feature_list(item).iter().any(|f| reach.contains(f))
            || (reach.contains("default") && item.get("default-features").and_then(Item::as_bool) != Some(false))
    };
    for (table, ..) in all.iter().filter(|l| l.2 == c && turns(&l.3)) {
        let at = table.join(".");
        match all.iter().find(|l| l.0 == *table && l.2 == p) {
            Some((_, key, ..)) => {
                let added = outside::widen_line(outside::table_at(doc, table), key, &outside::tree_item(Some(x)));
                if !added.is_empty() {
                    let added = added.join(", ");
                    report.push(format!("{short}: {at} {key} gains features {added}, as {c} turned them on"));
                }
            }
            None if table.last().is_some_and(|t| t == "dev-dependencies") => {
                outside::table_at(doc, table).insert(p, outside::tree_item(Some(x)));
                report.push(format!("{short}: {at} lists {p} with features {x}, as {c} turned them on"));
            }
            None => report.push(format!(
                "{short}: its {at} line for {c} turned on {p}'s feature {x} through {c}; it lapses, as {short} lists no {p} \
                 in {at}"
            )),
        }
    }
    let c_keys: BTreeSet<&str> = all.iter().filter(|l| l.2 == c).map(|l| l.1.as_str()).collect();
    let p_key = all.iter().find(|l| l.0.last().is_some_and(|t| t == "dependencies") && l.2 == p).map(|l| l.1.clone());
    let names: Vec<String> = match doc.get("features").and_then(Item::as_table_like) {
        Some(t) => t.iter().map(|(k, _)| k.to_string()).collect(),
        None => Vec::new(),
    };
    for z in names {
        let places: Vec<bool> = outside::entries(doc, &z)
            .iter()
            .filter_map(|e| {
                let (k, w) = e.split_once('/')?;
                (c_keys.contains(k.trim_end_matches('?')) && reach.contains(w)).then_some(k.ends_with('?'))
            })
            .collect();
        if places.is_empty() {
            continue;
        }
        let Some(key) = &p_key else {
            report.push(format!(
                "{short}: its feature {z} turned on {p}'s feature {x} through {c}; it lapses, as {short} lists no {p} in \
                 its dependencies"
            ));
            continue;
        };
        let weak = weak || places.iter().all(|w| *w);
        let entry = format!("{key}{}/{x}", if weak { "?" } else { "" });
        let Some(list) = doc.get_mut("features").and_then(|f| f.get_mut(&z)).and_then(Item::as_array_mut) else {
            continue;
        };
        if !list.iter().any(|v| v.as_str() == Some(entry.as_str())) {
            list.push(entry.as_str());
            list.fmt();
            report.push(format!("{short}: feature {z} turns on {entry}, as {c} turned it on"));
        }
    }
    Ok(())
}

/// Settles each line [`outside::apply`] kept for a feature's entry naming it (`kept`: with its crate's number, after
/// every manifest's apply): one of the tree's crates, as this module says; an outside crate's stays, reported.
/// `packages`, `shorts`: each crate's package and its short name, by number.
pub fn settle(
    docs: &mut [DocumentMut],
    packages: &[String],
    shorts: &[String],
    kept: &[(usize, Line)],
    report: &mut Vec<String>,
) -> Result<(), String> {
    let number: HashMap<&str, usize> = packages.iter().enumerate().map(|(n, p)| (p.as_str(), n)).collect();
    for (c, (table, key)) in kept {
        let c = *c;
        let package = lines(&docs[c], false).into_iter().find(|l| l.0 == *table && l.1 == *key).map(|l| l.2);
        let Some(p) = package.filter(|p| number.contains_key(p.as_str())) else {
            report.push(format!("{}: keeps {key}, which a feature names", shorts[c]));
            continue;
        };
        let before = builds(docs, packages, &number);
        let naming = |e: &str| {
            let named = e.strip_prefix("dep:").or_else(|| e.split_once('/').map(|(k, _)| k.trim_end_matches('?')));
            named == Some(key.as_str())
        };
        let forwards = outside::retain_entries(&mut docs[c], |_, e| !naming(e));
        for (y, e) in &forwards {
            report.push(format!("{}: feature {y} no longer turns on {e}", shorts[c]));
        }
        if let Some(t) = outside::get_table_mut(&mut docs[c], table) {
            t.remove(key);
        }
        outside::drop_empty(&mut docs[c]);
        report.push(format!("{}: {} no longer lists {key}", shorts[c], table.join(".")));
        if losses(shorts, &before, &builds(docs, packages, &number)).is_empty() {
            continue;
        }
        for (y, e) in &forwards {
            let Some((k, x)) = e.split_once('/') else {
                return Err(format!(
                    "{}: its feature {y} turned on {e}, all that named {key} after the move, and builds need what it \
                     brought: a forward turning on a line is not built yet",
                    shorts[c]
                ));
            };
            let reach = reaching(&docs[c], y);
            for q in (0..docs.len()).filter(|&q| q != c) {
                mirror(&mut docs[q], &shorts[q], &packages[c], &reach, (&p, x, k.ends_with('?')), report)?;
            }
        }
        // What the forward turned on that a build still loses came through crates no longer listing its package: it
        // lapses ([`mirror`]). Any other loss is refused.
        let forwarded: BTreeSet<&str> = forwards.iter().filter_map(|(_, e)| e.split_once('/').map(|(_, x)| x)).collect();
        let (lapsed, left): (Vec<Loss>, Vec<Loss>) = lost(&before, &builds(docs, packages, &number))
            .into_iter()
            .partition(|(_, q, x)| *q == p && forwarded.contains(x.as_str()));
        for l in &lapsed {
            report.push(format!("{}: {}, as no crate between lists {p} to keep it on", shorts[c], said(shorts, l)));
        }
        if let Some(lost) = left.first() {
            return Err(format!(
                "{}: its features' entries naming {key}, all that named it after the move, go; then {}",
                shorts[c],
                said(shorts, lost)
            ));
        }
    }
    Ok(())
}

/// Whether a held item is in its crate's manifest still ([`settle`] may have taken an entry naming a forward's line).
fn present(doc: &DocumentMut, item: &TurnedOn) -> bool {
    match item {
        TurnedOn::Line((table, key)) => outside::get_table(doc, table).is_some_and(|t| t.contains_key(key)),
        TurnedOn::Entry(x, e) => outside::entries(doc, x).contains(e),
    }
}

/// Takes a held item out of its crate's manifest (a table left with no line goes); whether its crate could keep it: an
/// entry always, a dev line while the library table beside it lists its package, not optional.
fn take(doc: &mut DocumentMut, item: &TurnedOn) -> bool {
    let keeps = match item {
        TurnedOn::Line((table, key)) => {
            let mut lib = table.clone();
            *lib.last_mut().expect("a table") = "dependencies".to_string();
            let listed = outside::get_table(doc, &lib).and_then(|t| t.get(key)).is_some_and(|i| !outside::optional(i));
            if let Some(t) = outside::get_table_mut(doc, table) {
                t.remove(key);
            }
            listed
        }
        TurnedOn::Entry(x, e) => {
            outside::retain_entries(doc, |y, f| y != x.as_str() || f != e.as_str());
            true
        }
    };
    outside::drop_empty(doc);
    keeps
}

/// What a held item's staying says (`kept`), or its going, as [`outside::apply`] says it.
fn held_said(item: &TurnedOn, kept: bool) -> String {
    match (item, kept) {
        (TurnedOn::Line((table, key)), true) => format!("{} keeps {key}", table.join(".")),
        (TurnedOn::Line((table, key)), false) => format!("{} no longer lists {key}", table.join(".")),
        (TurnedOn::Entry(x, e), true) => format!("feature {x} keeps turning on {e}"),
        (TurnedOn::Entry(x, e), false) => format!("feature {x} no longer turns on {e}"),
    }
}

/// Settles what [`outside::apply`] held of what turned a feature on (`held`: with its crate's number), after every
/// manifest's apply and [`settle`]: each in turn goes unless a build of the tree's crates would lose by its going a
/// feature it had before the move (`was`: every manifest before it, none for a crate the move makes), of a package
/// still in that build; then it stays, reported with that loss. A dev line whose package its crate no longer lists in
/// the library table beside it goes all the same: cargo denies a line no code uses. Each loss left is reported.
pub fn keep_turned_on(
    docs: &mut [DocumentMut],
    was: &[Option<DocumentMut>],
    packages: &[String],
    shorts: &[String],
    held: &[(usize, TurnedOn)],
    report: &mut Vec<String>,
) {
    let number: HashMap<&str, usize> = packages.iter().enumerate().map(|(n, p)| (p.as_str(), n)).collect();
    let bare = |p: &str| -> DocumentMut { format!("[package]\nname = \"{p}\"\n").parse().expect("a package's table") };
    let base: Vec<DocumentMut> = was.iter().zip(packages).map(|(w, p)| w.clone().unwrap_or_else(|| bare(p))).collect();
    let base = builds(&base, packages, &number);
    let lost_now = |docs: &[DocumentMut]| lost(&base, &builds(docs, packages, &number));
    let mut now = lost_now(docs);
    for (c, item) in held {
        if !present(&docs[*c], item) {
            continue;
        }
        let mut trial = docs.to_vec();
        let keeps = take(&mut trial[*c], item);
        let after = lost_now(&trial);
        match after.difference(&now).next() {
            Some(loss) if keeps => {
                report.push(format!("{}: {}: {}", shorts[*c], held_said(item, true), said(shorts, loss)));
            }
            _ => {
                report.push(format!("{}: {}", shorts[*c], held_said(item, false)));
                docs[*c] = trial.swap_remove(*c);
                now = after;
            }
        }
    }
    for (i, p, f) in &now {
        let (whose, lose) = if i % 2 == 0 { ("library", "loses") } else { ("tests", "lose") };
        let who = &shorts[i / 2];
        report.push(format!("{who}'s {whose} {lose} {p}'s feature {f}, on before the move: nothing kept it"));
    }
}

/// Turns on what each crate's code needs after the move (`needs`, a crate each) and no line of the finished manifests
/// does: a feature it had before through another crate's line, that crate gone from its build with its last reader
/// ([`outside::apply`] left the need as it was; the landing gate's records, whose tests had base's writer on through
/// listening). A line's need is written on the line, a dev line made where there is none; a feature's, among its entries.
/// Each is reported.
pub fn meet(docs: &mut [DocumentMut], needs: &[&Needs], packages: &[String], shorts: &[String], report: &mut Vec<String>) {
    let number: HashMap<&str, usize> = packages.iter().enumerate().map(|(n, p)| (p.as_str(), n)).collect();
    let package = |key: &str, item: &Item| item.get("package").and_then(Item::as_str).unwrap_or(key).to_string();
    for (c, need) in needs.iter().enumerate() {
        for ((table, key), (_, item)) in &need.lines {
            let dev = table.last().map(String::as_str) == Some("dev-dependencies");
            let built = build(docs, packages, &number, c, dev);
            let of = package(key, item);
            let unmet = outside::feature_list(item).into_iter().any(|f| !built.on.contains(&(of.clone(), f)));
            // An optional line's crate is in no build but its feature's: that feature's entries say what it needs.
            if !unmet || (!dev && !built.packages.contains(&of)) {
                continue;
            }
            let lines = outside::table_at(&mut docs[c], table);
            let added = if lines.contains_key(key) {
                outside::widen_line(lines, key, item)
            } else {
                lines.insert(key, item.clone());
                outside::feature_list(item)
            };
            report.push(format!("{}: {} {key} turns on {} itself: its code needs it, and what did has gone", shorts[c], table.join("."), added.join(", ")));
        }
        for (x, e) in need.entries.iter().filter(|(x, _)| has_feature(&docs[c], x)).cloned().collect::<Vec<_>>() {
            let Some((key, f)) = e.split_once('/') else { continue };
            let listed = lines(&docs[c], false).into_iter().find(|l| l.1 == key.trim_end_matches('?'));
            let Some((.., of, _)) = listed else { continue };
            if build_with(docs, packages, &number, c, false, Some(&x)).on.contains(&(of, f.to_string())) {
                continue;
            }
            if let Some(list) = outside::table_at(&mut docs[c], &["features".to_string()]).get_mut(&x).and_then(Item::as_array_mut) {
                list.push(e.as_str());
                list.fmt();
                report.push(format!("{}: feature {x} turns on {e} itself: its code needs it, and what did has gone", shorts[c]));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn docs(texts: &[&str]) -> (Vec<DocumentMut>, Vec<String>) {
        let docs: Vec<DocumentMut> = texts.iter().map(|t| t.parse().unwrap()).collect();
        let packages = docs.iter().map(|d| d["package"]["name"].as_str().unwrap().to_string()).collect();
        (docs, packages)
    }

    fn on(b: &Build) -> Vec<String> {
        b.on.iter().map(|(p, f)| format!("{p}/{f}")).collect()
    }

    #[test]
    fn a_build_turns_on_its_lines_features_and_their_entries() {
        let (docs, packages) = docs(&[
            concat!(
                "[package]\nname = \"t\"\n",
                "[dependencies]\nu = { features = [\"f\"] }\n[dev-dependencies]\nv = { features = [\"tu\"] }\n",
            ),
            concat!(
                "[package]\nname = \"u\"\n[features]\nf = [\"w/g\", \"h\"]\nh = [\"dep:o\"]\n",
                "[dependencies]\nw = {}\no = { optional = true }\n",
            ),
            concat!(
                "[package]\nname = \"v\"\n[features]\ntu = [\"w?/x\", \"o?/y\"]\n",
                "[dependencies]\nw = { default-features = false }\no = { optional = true }\n",
            ),
            "[package]\nname = \"w\"\n[features]\ndefault = []\ng = []\nx = []\n",
        ]);
        let number: HashMap<&str, usize> = packages.iter().enumerate().map(|(n, p)| (p.as_str(), n)).collect();
        let library = build(&docs, &packages, &number, 0, false);
        assert_eq!(library.packages, BTreeSet::from(["o", "t", "u", "w"].map(String::from)), "o by u's h, not v's");
        assert_eq!(on(&library), ["o/default", "u/f", "u/h", "w/default", "w/g"], "u has no default; o's is outside");
        let tests = build(&docs, &packages, &number, 0, true);
        assert_eq!(tests.packages.len(), 5, "v by the dev line");
        // v's `o?/y` turns nothing on: v's own line for o is optional and off, whatever u's is.
        assert_eq!(on(&tests), ["o/default", "u/f", "u/h", "v/tu", "w/default", "w/g", "w/x"]);
    }

    #[test]
    fn what_turned_a_feature_on_stays_where_a_build_had_it_through_that_alone_else_goes() {
        let texts = [
            "[package]\nname = \"a\"\n[features]\ntu = []\n",
            concat!(
                "[package]\nname = \"c\"\n[features]\ntu = [\"a/tu\"]\n",
                "[dependencies]\na = {}\n[dev-dependencies]\na = { features = [\"tu\"] }\n",
            ),
            "[package]\nname = \"d\"\n[dependencies]\nc = {}\n[dev-dependencies]\nc = { features = [\"tu\"] }\n",
            concat!(
                "[package]\nname = \"e\"\n[features]\ntu = [\"a/tu\"]\n",
                "[dependencies]\na = {}\n",
                "[dev-dependencies]\na = { features = [\"tu\"] }\nc = { features = [\"tu\"] }\n",
            ),
            "[package]\nname = \"f\"\n[dependencies]\nc = {}\n[dev-dependencies]\na = { features = [\"tu\"] }\n",
        ];
        let (mut after, packages) = docs(&texts);
        let was: Vec<Option<DocumentMut>> = after.iter().cloned().map(Some).collect();
        let dev = || TurnedOn::Line((vec!["dev-dependencies".to_string()], "a".to_string()));
        let entry = || TurnedOn::Entry("tu".to_string(), "a/tu".to_string());
        // c's: its own tests and d's had a's feature through them alone. e's: c's entry turns it on in e's tests too,
        // and no build turns e's feature on. f's: it lists a in no library table.
        let held = [(1, dev()), (1, entry()), (3, dev()), (3, entry()), (4, dev())];
        let mut report = Vec::new();
        keep_turned_on(&mut after, &was, &packages, &packages, &held, &mut report);
        let said = [
            "c: dev-dependencies keeps a: c's tests would lose a's feature tu",
            "c: feature tu keeps turning on a/tu: d's tests would lose a's feature tu",
            "e: dev-dependencies no longer lists a",
            "e: feature tu no longer turns on a/tu",
            "f: dev-dependencies no longer lists a",
            "f's tests lose a's feature tu, on before the move: nothing kept it",
        ];
        assert_eq!(report, said);
        assert_eq!(after[1].to_string(), texts[1], "c keeps both");
        let e = concat!(
            "[package]\nname = \"e\"\n[features]\ntu = []\n",
            "[dependencies]\na = {}\n[dev-dependencies]\nc = { features = [\"tu\"] }\n",
        );
        assert_eq!(after[3].to_string(), e);
        let f = "[package]\nname = \"f\"\n[dependencies]\nc = {}\n";
        assert_eq!(after[4].to_string(), f, "a table left empty goes");
    }

    #[test]
    fn a_feature_is_reached_through_plain_entries() {
        let text = "[package]\nname = \"t\"\n[features]\na = [\"b\"]\nb = [\"c\"]\nc = [\"x/y\"]\nd = [\"x/c\"]\n";
        let (docs, _) = docs(&[text]);
        assert_eq!(reaching(&docs[0], "c"), BTreeSet::from(["a", "b", "c"].map(String::from)));
    }
}
