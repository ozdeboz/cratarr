//! What judges a copy whole, in the one place that does (`held_in`, SCENARIOS-VR01 VR8, VR13 (c), VR14, VR21, VR46, VR47, VR48;
//! VR12 rule 6): the pick alone, a guess never (but one today's pairing confirms), no tie broken by a source's name, the timed
//! lists alone while one is kept; and the facts' and lists' rows a merge and retention move (VR40, VR41).

use cratarr_domain::facts::Reference;
use cratarr_store::catalogue::testing::{catalogue, judging_record, salt};
use cratarr_discography::discography_catalogue::{CatalogueTracklists, CatalogueRecordRows};
use crate::app::app_catalogue::AppCatalogue;
use cratarr_records::app::records_catalogue::RecordsCatalogue;

/// VR41 and FA16 (kind 3): a merge moves facts and lists. `al-75` into `al-70`: Discogs' year on `M70` one row, the later; the years
/// of `R75` and `R70` both kept; Discogs' lists of one reference (`M70`) one row, the later; MusicBrainz's two releases' lists both
/// kept; `al-70`'s count stays none (al-75's worked out, never carried); nothing left on `al-75`. Red first: INSERT OR IGNORE kept
/// the target's row whatever its `at`, and the 10 was lost.
#[test]
fn a_merge_moves_its_facts() {
    let cat = catalogue();
    let (into, from) = (judging_record(&cat, "Salt Lines"), judging_record(&cat, "Salt Lines (deluxe)"));
    for (r, discogs_at, discogs_year) in [(into, 1, "2014"), (from, 2, "2015")] {
        cat.file().write_blocking(|cat_tx| cat.said(cat_tx, r, "year", "discogs", "master:M70", Some(discogs_year), discogs_at)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.keep_list(cat_tx, r, &Reference::new("discogs", "master", "M70"), &salt(12), discogs_at)).unwrap();
    }
    cat.file().write_blocking(|cat_tx| cat.said(cat_tx, from, "year", "musicbrainz", "release:R75", Some("2016"), 3)).unwrap();
    cat.file().write_blocking(|cat_tx| cat.said(cat_tx, into, "year", "musicbrainz", "release:R70", Some("2014"), 1)).unwrap();
    cat.file().write_blocking(|cat_tx| cat.keep_list(cat_tx, from, &Reference::new("musicbrainz", "release", "R75"), &salt(10), 3)).unwrap();
    cat.file().write_blocking(|cat_tx| cat.keep_list(cat_tx, into, &Reference::new("musicbrainz", "release", "R70"), &salt(9), 1)).unwrap();
    cat.db().execute("UPDATE records SET counting = 'musicbrainz', counted_by_hand = 0 WHERE id = ?1", [from]).unwrap();
    cat.file().write_blocking(|cat_tx| cat.merge_records(cat_tx, from, into)).unwrap();
    let facts: Vec<(String, String, Option<String>)> = cat.facts_said(into).unwrap().into_iter().map(|s| (s.source, s.of, s.value)).collect();
    assert_eq!(
        facts,
        [
            ("discogs".to_string(), "master:M70".to_string(), Some("2015".to_string())),
            ("musicbrainz".to_string(), "release:R70".to_string(), Some("2014".to_string())),
            ("musicbrainz".to_string(), "release:R75".to_string(), Some("2016".to_string())),
        ],
        "the later at stays; two releases' years both kept"
    );
    let lists: Vec<(String, usize, i64)> = cat.lists_kept(into).unwrap().into_iter().map(|l| (l.reference.value, l.tracks.len(), l.at)).collect();
    assert_eq!(lists, [("M70".to_string(), 12, 2), ("R70".to_string(), 9, 1), ("R75".to_string(), 10, 3)], "one row per reference, the later");
    assert_eq!(cat.record(into).unwrap().unwrap().counting, None, "a worked-out count is never carried");
    let left: i64 = cat.db().query_row("SELECT (SELECT count(*) FROM facts WHERE record = ?1) + (SELECT count(*) FROM reference_tracks WHERE record = ?1)", [from], |r| r.get(0)).unwrap();
    assert_eq!(left, 0, "no row left on the merged id");
}
