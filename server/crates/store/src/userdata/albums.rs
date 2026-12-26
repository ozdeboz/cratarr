//! Where the user data names an album, and what a place's rows do when two of them meet on one record: each place by its own
//! rule. `IndexData::follow_records` walks them all when a record is joined into another
//! (docs/explanation/records-and-copies.md). The lists part the places by the id they went by before a record had one for
//! life: a copy's own (what was played, starred or heard), or the Music-form one (tags, hand facts, words).

use rusqlite::types::Value;

use super::moved::{Columns, Merge, Place, Row, annotations, imports, int, last_change, later, said};

/// In a review's undo key: a Keep queued for conversion, by the server's album id (its job has the real key).
pub const JOB: &str = "job:";

/// The first met stands: the main library's, as the lists run main libraries first.
fn first(_: &Columns, _: &mut Row, _: &Row) {}

/// The earlier stands, whole: when a record came, and where from; when a tag was first set.
fn earlier(c: &Columns, into: &mut Row, from: &Row) {
    let at = c.at("at");
    if int(from, at) < int(into, at) {
        *into = from.clone();
    }
}

/// The one said last stands: a copy holds one.
fn last_said(c: &Columns, into: &mut Row, from: &Row) {
    later(c, into, from, "at", "album");
}

/// One that found a release before one that found none, whichever library's.
fn found(c: &Columns, into: &mut Row, from: &Row) {
    let at = c.at("found");
    if into[at] == Value::Null && from[at] != Value::Null {
        *into = from.clone();
    }
}

/// Facts before none, then the later.
fn facts(c: &Columns, into: &mut Row, from: &Row) {
    let at = c.at("facts");
    match (into[at] == Value::Null, from[at] == Value::Null) {
        (true, false) => *into = from.clone(),
        (false, true) => {}
        _ => later(c, into, from, "at", "subject"),
    }
}

/// One with genres before one asked in vain (`''`).
fn genres(c: &Columns, into: &mut Row, from: &Row) {
    let at = c.at("genres");
    if into[at] == Value::Text(String::new()) {
        *into = from.clone();
    }
}

/// The higher rule, as what an older one found is asked again; then one with a type.
fn types(c: &Columns, into: &mut Row, from: &Row) {
    let (rule, kind) = (c.at("rule"), c.at("primary_type"));
    if int(from, rule) > int(into, rule) || (int(from, rule) == int(into, rule) && into[kind] == Value::Null) {
        *into = from.clone();
    }
}

/// A table that is all albums, by its `album`.
const fn whole(table: &'static str, merge: Merge, differs: &'static [&'static str]) -> Place {
    Place { name: table, table, key: "album", only: "1", prefix: "", merge, differs }
}

/// By a copy's own id.
pub const BY_ID: [Place; 10] = [
    Place { name: "annotation: albums", table: "annotation", key: "item", only: "kind = 'album'", prefix: "", merge: annotations, differs: &[] },
    whole("added", earlier, &[]),
    Place { name: "imported: albums", table: "imported", key: "item", only: "kind = 'album'", prefix: "", merge: imports, differs: &[] },
    whole("album_matches", found, &["found"]),
    whole("album_complete", first, &["found", "discs"]),
    whole("record_references", first, &["chosen"]),
    whole("discogs_genres", genres, &[]),
    Place { name: "release_types: albums", table: "release_types", key: "key", only: "key LIKE 'dc:%'", prefix: "dc:", merge: types, differs: &[] },
    whole("renumber_matched", first, &[]),
    Place { name: "change_at: albums", table: "change_at", key: "item", only: "item LIKE 'album:cratarr/%'", prefix: ITEM, merge: last_change, differs: &[] },
];

/// By the Music-form id. A base on two records goes to both: each shows what it showed.
pub const BY_BASE: [Place; 5] = [
    whole("album_tags", earlier, &[]),
    whole("record_overrides", first, &["value"]),
    Place { name: "words: albums", table: "words", key: "subject", only: "subject LIKE 'album:%'", prefix: "album:", merge: said, differs: &[] },
    Place { name: "words_asked: albums", table: "words_asked", key: "subject", only: "subject LIKE 'album:%'", prefix: "album:", merge: said, differs: &[] },
    Place { name: "discogs_facts: albums", table: "discogs_facts", key: "subject", only: "subject LIKE 'album:%'", prefix: "album:", merge: facts, differs: &[] },
];

/// A copy's, not a record's: kept by (record, folder), so a new copy of a kept record is not "promoted already".
pub const REVIEWS: Place = whole("album_review", last_said, &[]);
pub const HEARD: Place = whole("intake_heard", last_said, &[]);

/// An album of Cratarr's own as the change log and `change_at` name it (`item_id`).
const ITEM: &str = "album:cratarr/";
