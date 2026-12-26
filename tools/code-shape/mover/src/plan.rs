//! The code-shape tool's plan (`target-units.tsv`): which unit goes to which crate. A unit is a whole file (its path from
//! the workspace's root) or an item (`<file>#<descriptors>`); `-` as the crate it goes to deletes it.

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unit {
    File(String),
    Item { file: String, descriptors: String },
}

#[derive(Clone, Debug)]
pub struct Row {
    pub unit: Unit,
    pub from: String,
    /// The crate it goes to; none when it is deleted.
    pub to: Option<String>,
    pub why: String,
}

pub fn parse(tsv: &str) -> Result<Vec<Row>, String> {
    let mut lines = tsv.lines();
    let head: Vec<&str> = lines.next().ok_or("an empty plan")?.split('\t').collect();
    let col = |name: &str| head.iter().position(|c| *c == name).ok_or_else(|| format!("the plan has no {name} column"));
    let (u, f, t, w) = (col("unit")?, col("from")?, col("to")?, col("why")?);
    let mut rows = Vec::new();
    for (n, line) in lines.enumerate().filter(|(_, l)| !l.is_empty()) {
        let cells: Vec<&str> = line.split('\t').collect();
        let cell = |i: usize| cells.get(i).copied().ok_or_else(|| format!("plan line {}: no column {}", n + 2, i + 1));
        let unit = match cell(u)?.split_once('#') {
            Some((file, d)) => Unit::Item { file: file.into(), descriptors: d.into() },
            None => Unit::File(cell(u)?.into()),
        };
        let to = Some(cell(t)?).filter(|t| *t != "-").map(String::from);
        rows.push(Row { unit, from: cell(f)?.into(), to, why: cell(w)?.into() });
    }
    Ok(rows)
}

/// A rules table `name` of two columns or more (a `#` line is a comment): its first column to its second.
pub fn table(tsv: &str, name: &str) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for line in tsv.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let (key, value) = match line.split('\t').collect::<Vec<_>>()[..] {
            [key, value, ..] => (key, value),
            _ => return Err(format!("{name}: {line}: two columns at least")),
        };
        if out.insert(key.to_string(), value.to_string()).is_some() {
            return Err(format!("{name}: {key}: twice"));
        }
    }
    Ok(out)
}

/// The rules' places (`places.tsv`): a whole file (its path from the workspace's root) to its path below the source
/// folder of the crate it goes to.
pub fn places(tsv: &str) -> Result<BTreeMap<String, String>, String> {
    table(tsv, "places")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_items_and_deletions_read_as_the_tool_writes_them() {
        let rows = parse(
            "unit\tfrom\tto\tlines\twhy\ncrates/a/src/x.rs\ta\tb\t3\tw\ncrates/a/src/y.rs#y/Z#\ta\t-\t5\tgone\n",
        )
        .unwrap();
        assert_eq!(rows[0].unit, Unit::File("crates/a/src/x.rs".into()));
        assert_eq!(rows[0].to.as_deref(), Some("b"));
        assert_eq!(rows[1].unit, Unit::Item { file: "crates/a/src/y.rs".into(), descriptors: "y/Z#".into() });
        assert_eq!(rows[1].to, None);
    }

    #[test]
    fn places_read_as_the_rules_write_them() {
        let p = places("# a whole file\tits path\twhy\ncrates/a/src/ids.rs\tids/served.rs\tb has its own\n").unwrap();
        assert_eq!(p.get("crates/a/src/ids.rs").map(String::as_str), Some("ids/served.rs"));
        assert_eq!(p.len(), 1);
        assert!(places("x.rs\ty.rs\tw\nx.rs\tz.rs\tw\n").is_err(), "placed twice");
    }
}
