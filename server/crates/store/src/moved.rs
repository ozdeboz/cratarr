//! Ids that move, in what is not a table: what `crates` walks, the crates' pictures, the JSON inside the journal's `changes` and
//! a preference. A take goes through them (`Serve::follow_taken`), by one map made by whoever calls: nothing here reads the
//! catalogue, so a hand-made map tests it. An id no map holds stays as it is, and is counted. The map of what the first start of
//! 0.16 moved (decision 0101 point 21) is read the same way (`Catalogue::moved`).

use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use cratarr_rules::crates::Condition;
use cratarr_domain::ids::served as ids;

/// A table or a store as the migration's report reads it (`userdata::put_migration_part`): its rows before and after, how
/// many ids in it moved, and how many rows met another under one key and became one with it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Table {
    pub name: String,
    pub before: u64,
    pub after: u64,
    pub moved: u64,
    pub merged: u64,
}

/// What found no match in one place: how many, and up to ten of them, each named once. They stay as they were.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Unmatched {
    pub what: String,
    pub count: u64,
    pub sample: Vec<String>,
}

/// How many samples an unmatched row keeps.
const SAMPLES: usize = 10;

/// What a step of the move found, in the report's lists. `differed`: two rows of one record said different things where only
/// one can stand; the first met stood, so the other is gone, counted as `Unmatched` is, by the record it spoke of.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub tables: Vec<Table>,
    pub unmatched: Vec<Unmatched>,
    pub differed: Vec<Unmatched>,
}

/// How a list reads in the report. An id that came several times is named once, as the rows of one id come together.
fn listed(what: &str, mut ids: Vec<String>) -> Unmatched {
    let count = ids.len() as u64;
    ids.dedup();
    ids.truncate(SAMPLES);
    Unmatched { what: what.to_string(), count, sample: ids }
}

impl Report {
    pub fn table(&mut self, name: &str, before: u64, after: u64, moved: u64) {
        self.tables.push(Table { name: name.to_string(), before, after, moved, merged: 0 });
    }

    /// A place's ids that found no match: a row for each place, none found too, so the report says it looked.
    pub fn unmatched(&mut self, what: &str, ids: Vec<String>) {
        self.unmatched.push(listed(what, ids));
    }

    /// A place's rows where two said different things: a row for each such place, none found too.
    pub fn differed(&mut self, what: &str, records: Vec<String>) {
        self.differed.push(listed(what, records));
    }

    /// One walk over a place: its rows and what it found.
    pub fn walked(&mut self, name: &str, rows: u64, walk: Walk) {
        self.table(name, rows, rows, walk.moved);
        self.unmatched(name, walk.unmatched);
    }

    /// The rows of one table, by its name.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn table_named(&self, name: &str) -> Option<&Table> {
        self.tables.iter().find(|t| t.name == name)
    }

    /// How many found no match, in all.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn unmatched_count(&self) -> u64 {
        self.unmatched.iter().map(|u| u.count).sum()
    }

}

/// What walking one place found.
#[derive(Debug, Default)]
pub struct Walk {
    pub moved: u64,
    pub unmatched: Vec<String>,
}

/// What the move goes by, whoever made it.
#[derive(Debug, Clone, Default)]
pub struct Moved {
    /// An old id to what it became, of any kind, as served: `al-<hash>` to `al-<record>`, `ar-<hash>` to `ar-<id>`, `tr-<a>`
    /// to `tr-<b>` where two copies' tracks became one.
    pub ids: HashMap<String, String>,
    /// A playlist line as a crate's left-out list and what is excluded kept it, to its track's song id (0101: lines to tracks).
    pub lines: HashMap<String, String>,
}

/// The lists of `list`'s key, where it is one: each item of a store's list.
fn items_of<'j>(v: &'j mut Json, key: &str) -> impl Iterator<Item = &'j mut Json> {
    v.get_mut(key).and_then(Json::as_array_mut).into_iter().flatten()
}

/// The values of the map at `key`, where it is one.
fn values_of<'j>(v: &'j mut Json, key: &str) -> impl Iterator<Item = &'j mut Json> {
    v.get_mut(key).and_then(Json::as_object_mut).into_iter().flat_map(|m| m.values_mut())
}

/// A list's strings, each through `one`: two that become one are one.
pub fn each(list: &mut Json, mut one: impl FnMut(&str) -> Option<String>) {
    let Some(items) = list.as_array_mut() else { return };
    let mut kept: Vec<Json> = Vec::with_capacity(items.len());
    for item in items.drain(..) {
        let item = item.as_str().and_then(&mut one).map_or(item, Json::from);
        if !kept.contains(&item) {
            kept.push(item);
        }
    }
    *items = kept;
}

/// Two values of one crate that were two before the move. Lists join, each item once, and a fit's by each of its lists; of two
/// settings the first in the store's order stays: they said different things of what is one crate now, and nothing says which
/// was meant.
fn fold(kept: &mut Json, other: Json) {
    match (kept, other) {
        (Json::Array(kept), Json::Array(other)) => {
            for item in other {
                if !kept.contains(&item) {
                    kept.push(item);
                }
            }
        }
        (Json::Object(kept), Json::Object(other)) => {
            for (key, value) in other {
                match kept.get_mut(&key) {
                    Some(mine) => fold(mine, value),
                    None => {
                        kept.insert(key, value);
                    }
                }
            }
        }
        _ => {}
    }
}

impl Moved {
    /// What an id became, counted. An album's or an artist's old id with nowhere to go is noted; a track's id with no merge,
    /// an id for life or another server's is simply as it was.
    pub fn id(&self, id: &str, walk: &mut Walk) -> Option<String> {
        if let Some(new) = self.ids.get(id) {
            walk.moved += 1;
            return Some(new.clone());
        }
        if (id.starts_with(cratarr_rules::ids::ALBUM) || id.starts_with(cratarr_rules::ids::ARTIST)) && !ids::for_life(id) {
            walk.unmatched.push(id.to_string());
        }
        None
    }

    /// A crate's id: a Sounds like goes with its seed, its count kept (`like:<item>[@<count>]`). Any other's is its own.
    pub fn crate_id(&self, id: &str, walk: &mut Walk) -> Option<String> {
        let rest = id.strip_prefix(cratarr_rules::crates::LIKE)?;
        let (item, count) = rest.rsplit_once('@').map_or((rest, None), |(item, count)| (item, Some(count)));
        let new = self.id(item, walk)?;
        Some(match count {
            Some(count) => format!("{}{new}@{count}", cratarr_rules::crates::LIKE),
            None => format!("{}{new}", cratarr_rules::crates::LIKE),
        })
    }

    /// What a list of tracks holds: a line becomes its track's song id; a song id follows a merge. A line no track holds stays,
    /// reading as nothing, and is noted.
    pub fn track(&self, held: &str, walk: &mut Walk) -> Option<String> {
        if let Some(track) = self.lines.get(held) {
            walk.moved += 1;
            return Some(track.clone());
        }
        if cratarr_rules::ids::track_of(held).is_some() {
            return self.id(held, walk);
        }
        walk.unmatched.push(held.to_string());
        None
    }

    /// Conditions as JSON, what `crates::named_ids` reads moved by `crates::move_named`. Only a condition's `value` is written:
    /// a page's filter may hold what the server does not read.
    pub fn conditions(&self, list: &mut Json, walk: &mut Walk) {
        for c in list.as_array_mut().into_iter().flatten() {
            let Ok(was) = serde_json::from_value::<Condition>(c.clone()) else { continue };
            let mut one = [was.clone()];
            cratarr_rules::crates::move_named(&mut one, &mut |id| self.id(id, walk));
            if one[0].value != was.value
                && let Ok(value) = serde_json::to_value(&one[0].value)
            {
                c["value"] = value;
            }
        }
    }

    /// A map's keys that are crates' ids. Two old ids of one record meet here, and fold into the one crate.
    fn rekey(&self, map: &mut serde_json::Map<String, Json>, walk: &mut Walk) {
        for (key, value) in std::mem::take(map) {
            let key = self.crate_id(&key, walk).unwrap_or(key);
            match map.get_mut(&key) {
                Some(kept) => fold(kept, value),
                None => {
                    map.insert(key, value);
                }
            }
        }
    }

    /// `crates.json`, anyone's: conditions, albums left out, tracks left out and excluded, and every map kept by a crate's id.
    pub fn crates(&self, v: &mut Json, walk: &mut Walk) -> u64 {
        for c in items_of(v, "crates") {
            if let Some(conditions) = c.get_mut("conditions") {
                self.conditions(conditions, walk);
            }
        }
        for fit in values_of(v, "fits") {
            if let Some(rules) = fit.get_mut("rules") {
                self.conditions(rules, walk);
            }
        }
        for added in values_of(v, "added") {
            self.conditions(added, walk);
        }
        for albums in values_of(v, "left_out_albums") {
            each(albums, |id| self.id(id, walk));
        }
        for tracks in values_of(v, "left_out") {
            each(tracks, |held| self.track(held, walk));
        }
        if let Some(tracks) = v.get_mut("excluded") {
            each(tracks, |held| self.track(held, walk));
        }
        for key in ["favourites", "favourite_albums", "left_out", "left_out_albums", "fits", "added"] {
            if let Some(map) = v.get_mut(key).and_then(Json::as_object_mut) {
                self.rekey(map, walk);
            }
        }
        v.get("crates").and_then(Json::as_array).map_or(0, |c| c.len() as u64)
    }

}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    pub fn moved() -> Moved {
        let ids = [(OLD, "al-7"), (INCOMING, "al-7"), (ARTIST, "ar-3"), ("tr-9", "tr-4")].map(|(a, b)| (a.to_string(), b.to_string()));
        let lines = [("A/1.flac", "tr-1"), ("../in/A/1.mp3", "tr-1"), ("A/2.flac", "tr-2")].map(|(a, b)| (a.to_string(), b.to_string()));
        Moved { ids: ids.into(), lines: lines.into() }
    }

    pub const OLD: &str = "al-5vcUvYmuWJAgyxLXEUmaPz";

    pub const INCOMING: &str = "al-2e3jjYJ6JRxCOcLSRKg8qj";

    pub const ARTIST: &str = "ar-6ZlhpxBxPkCMTsT1I1QT0d";
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::testing::{OLD, moved};

    /// A count in a crate's id is the crate's own: `like:<item>@<count>`.
    #[test]
    fn a_sounds_likes_count_stays_with_it() {
        let mut walk = Walk::default();
        assert_eq!(moved().crate_id(&format!("like:{OLD}@50"), &mut walk).as_deref(), Some("like:al-7@50"));
        assert_eq!(moved().crate_id("like:list:pl-1", &mut walk), None, "a playlist's goes by the playlist");
        assert_eq!(moved().crate_id("c-12ab", &mut walk), None);
        assert_eq!(walk.moved, 1);
    }

    #[test]
    fn the_report_says_where_it_looked_and_keeps_ten_samples() {
        let mut r = Report::default();
        r.unmatched("nothing", Vec::new());
        r.unmatched("many", (0..25).map(|n| format!("al-{n}")).collect());
        assert_eq!(r.unmatched_count(), 25);
        assert_eq!((r.unmatched[0].count, r.unmatched[1].sample.len()), (0, 10));
    }
}
