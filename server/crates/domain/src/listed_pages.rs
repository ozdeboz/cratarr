//! Which album page of an artist's own Bandcamp account is a record's, by its title alone (LOOK-4, docs/reference/spec/discover.md;
//! BC-2): the titles are one artist's on both sides, so a title may say what a search by names never may. Pure.

use std::collections::HashSet;

use crate::identity::{fold, one_but_for_type};

/// A record as its title is looked for: its title, and what its source calls it (Album, EP, Single…, any case).
#[derive(Debug, Clone, Copy)]
pub struct Titled<'a> {
    pub title: &'a str,
    pub kind: Option<&'a str>,
}

/// The page in `listed` (its titles, in the account's order) each of one artist's `records` takes, by its index. The whole title first,
/// letters and digits alone, any case; for a record with no such page, the title but for "EP" or "LP" (`identity::one_but_for_type`),
/// where the record is of the type that word names, among the pages no record names whole. One hit or none: of two pages alike neither is
/// taken, and a page two records name is neither's.
pub fn pages(records: &[Titled], listed: &[&str]) -> Vec<Option<usize>> {
    let hits = |same: &dyn Fn(usize) -> bool| (0..listed.len()).filter(|i| same(*i)).collect::<Vec<usize>>();
    let whole: Vec<Vec<usize>> = records.iter().map(|r| hits(&|i| !fold(r.title).is_empty() && fold(listed[i]) == fold(r.title))).collect();
    let named: HashSet<usize> = whole.iter().flatten().copied().collect();
    let hits: Vec<Vec<usize>> = records.iter().zip(whole).map(|(r, w)| if w.is_empty() { hits(&|i| !named.contains(&i) && one_but_for_type(r.title, r.kind, listed[i])) } else { w }).collect();
    let one = |h: &Vec<usize>| match h[..] {
        [page] if hits.iter().filter(|other| other.contains(&page)).count() == 1 => Some(page),
        _ => None,
    };
    hits.iter().map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct Record {
        title: String,
        kind: Option<String>,
        page: Option<usize>,
    }

    #[derive(Deserialize)]
    struct Case {
        what: String,
        listed: Vec<String>,
        records: Vec<Record>,
    }

    /// LOOK-4: one page or none, by the title (`tests/vectors/listed-pages.json`).
    #[test]
    fn a_page_is_a_records_by_its_title_or_nobodys() {
        let cases: Vec<Case> = serde_json::from_str(include_str!("../tests/vectors/listed-pages.json")).unwrap();
        for Case { what, listed, records } in &cases {
            let titled: Vec<Titled> = records.iter().map(|r| Titled { title: &r.title, kind: r.kind.as_deref() }).collect();
            let listed: Vec<&str> = listed.iter().map(String::as_str).collect();
            assert_eq!(pages(&titled, &listed), records.iter().map(|r| r.page).collect::<Vec<_>>(), "{what}");
        }
    }
}
