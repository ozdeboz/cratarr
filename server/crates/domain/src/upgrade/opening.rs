//! Whether a data folder may be opened (SRV-9): 0.20 opens data a 0.18.x or 0.19.x Cratarr wrote, and nothing older. With
//! the upgrade steps from 0.16 to 0.18 gone, the marks those steps left are the test: data with every 0.18 mark has been
//! through them all; data missing one stops at start, untouched, its log line naming the way. Each mark lives in one of two
//! places, so [`MARKS_018`] says where. A data folder with 0.20's first step marked ([`FIRST_020`]) is 0.20's own, a fresh
//! install's too, and opens whatever else it holds. Pure: the start reads the stores' marks, hands them in, and acts on the
//! verdict.

use std::collections::BTreeSet;

/// Where a step's mark is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kept {
    /// `catalogue.sqlite`'s `meta`, by key.
    Catalogue,
    /// `userdata.sqlite`'s `migration_report`, by part.
    Userdata,
}

/// Every mark 0.18's step left, with where it lives: its catalogue parts (two of them kept in the user data) and the name-keyed
/// stores' parts. 0.18 ran after 0.17's and 0.16's steps, so these stand for theirs too. The steps are gone; their marks are
/// read only to tell a folder 0.20 can open (SRV-9).
pub const MARKS_018: [(Kept, &str); 20] = [
    (Kept::Catalogue, "018:facts"),
    (Kept::Catalogue, "018:wm"),
    (Kept::Catalogue, "018:fold"),
    (Kept::Catalogue, "018:covers"),
    (Kept::Catalogue, "018:names"),
    (Kept::Catalogue, "018:rows"),
    (Kept::Catalogue, "018:credits"),
    (Kept::Userdata, "018:artists"),
    (Kept::Userdata, "018:ghosts"),
    (Kept::Userdata, "018:crates"),
    (Kept::Userdata, "018:preferences"),
    (Kept::Userdata, "018:filters"),
    (Kept::Userdata, "018:journal"),
    (Kept::Userdata, "018:stamps"),
    (Kept::Userdata, "018:queues"),
    (Kept::Userdata, "018:discogs"),
    (Kept::Userdata, "018:photos"),
    (Kept::Userdata, "018:served"),
    (Kept::Userdata, "018:pictures"),
    (Kept::Userdata, "018:playlist_keys"),
];

/// 0.20's first step's id (SRV-12's step list, B1a): the one way a data folder is marked as 0.20's own. Kept in the catalogue's
/// `meta` until B1a's list holds it.
pub const FIRST_020: &str = "020:1";

/// The way forward a refused data folder's log line names.
pub const WAY: &str = "install 0.18.x, start it once, then 0.20";

/// What the start found: whether any store exists yet, and the marks each place holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub stores: bool,
    pub catalogue: BTreeSet<String>,
    pub userdata: BTreeSet<String>,
}

/// The verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opening {
    /// No store yet: a fresh install; 0.20's steps run from the first.
    Fresh,
    /// A 0.18.x or 0.19.x data folder: 0.20's steps run from the first.
    Upgrade,
    /// 0.20's own: its steps not yet done run, a half-done upgrade resumed.
    Open,
    /// Older than 0.18.x: nothing opened for writing; the marks missing, as "catalogue: 018:facts", in [`MARKS_018`]'s order.
    Stop { missing: Vec<String> },
}

/// Whether the data found may be opened, and how.
pub fn opening(found: &Found) -> Opening {
    if !found.stores {
        return Opening::Fresh;
    }
    if found.catalogue.contains(FIRST_020) {
        return Opening::Open;
    }
    let missing: Vec<String> = MARKS_018
        .iter()
        .filter(|(kept, mark)| {
            let place = match kept {
                Kept::Catalogue => &found.catalogue,
                Kept::Userdata => &found.userdata,
            };
            !place.contains(*mark)
        })
        .map(|(kept, mark)| format!("{}: {mark}", place_name(*kept)))
        .collect();
    if missing.is_empty() { Opening::Upgrade } else { Opening::Stop { missing } }
}

/// A place's name in a refused folder's list.
fn place_name(kept: Kept) -> &'static str {
    match kept {
        Kept::Catalogue => "catalogue",
        Kept::Userdata => "userdata",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(marks: &[&str]) -> BTreeSet<String> {
        marks.iter().map(|m| (*m).to_string()).collect()
    }

    /// A data folder as 0.18.12 leaves it, production's own: every 0.18 mark, the 0.17 and 0.16 ones beside them.
    fn at_018() -> Found {
        let mut catalogue = set(&["017:fold", "017:pages", "018:compacted", "018:round", "018:signals"]);
        let mut userdata = set(&["library ids", "records", "references"]);
        for (kept, mark) in MARKS_018 {
            match kept {
                Kept::Catalogue => catalogue.insert(mark.to_string()),
                Kept::Userdata => userdata.insert(mark.to_string()),
            };
        }
        Found { stores: true, catalogue, userdata }
    }

    #[test]
    fn no_store_yet_is_a_fresh_install() {
        assert_eq!(opening(&Found::default()), Opening::Fresh);
    }

    #[test]
    fn a_018_data_folder_upgrades() {
        assert_eq!(opening(&at_018()), Opening::Upgrade);
    }

    #[test]
    fn a_019_data_folder_upgrades_its_018_marks_whole_and_no_020_mark() {
        // 0.19 adds no mark of the old steps' and none of 0.20's: what it leaves is judged as 0.18's.
        let at_019 = at_018();
        assert!(!at_019.catalogue.contains(FIRST_020));
        assert_eq!(opening(&at_019), Opening::Upgrade);
    }

    #[test]
    fn a_017_data_folder_stops_naming_every_018_mark() {
        let at_017 = Found { stores: true, catalogue: set(&["017:fold", "017:pages"]), userdata: set(&["library ids", "records"]) };
        let missing: Vec<String> = MARKS_018
            .iter()
            .map(|(kept, mark)| format!("{}: {mark}", if *kept == Kept::Catalogue { "catalogue" } else { "userdata" }))
            .collect();
        assert_eq!(opening(&at_017), Opening::Stop { missing });
    }

    #[test]
    fn one_mark_missing_wherever_it_lives_stops_naming_it() {
        let mut found = at_018();
        found.userdata.remove("018:ghosts");
        assert_eq!(opening(&found), Opening::Stop { missing: vec!["userdata: 018:ghosts".to_string()] });
        // The same key in the other place is no mark.
        found.catalogue.insert("018:ghosts".to_string());
        assert_eq!(opening(&found), Opening::Stop { missing: vec!["userdata: 018:ghosts".to_string()] });
    }

    #[test]
    fn a_half_done_upgrade_opens_and_resumes() {
        let mut found = at_018();
        found.catalogue.insert(FIRST_020.to_string());
        assert_eq!(opening(&found), Opening::Open);
    }

    #[test]
    fn a_fresh_020_install_started_again_opens_with_no_018_mark() {
        let found = Found { stores: true, catalogue: set(&[FIRST_020]), userdata: BTreeSet::new() };
        assert_eq!(opening(&found), Opening::Open);
    }
}
