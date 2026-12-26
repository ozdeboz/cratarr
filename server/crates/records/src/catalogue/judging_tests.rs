//! What judges a copy whole, in the one place that does (`held_in`, SCENARIOS-VR01 VR8, VR13 (c), VR14, VR21, VR46, VR47, VR48;
//! VR12 rule 6): the pick alone, a guess never (but one today's pairing confirms), no tie broken by a source's name, the timed
//! lists alone while one is kept; and the facts' and lists' rows a merge and retention move (VR40, VR41).

use cratarr_domain::facts::Reference;
use cratarr_store::catalogue::testing::catalogue;
use cratarr_discography::discography_catalogue::testing::judging_keep;
use cratarr_store::catalogue::testing::judging_record;
use cratarr_discography::discography_catalogue::testing::of;
use cratarr_store::catalogue::testing::salt;
use cratarr_discography::discography_catalogue::DiscographyCatalogue;
use crate::app::records_catalogue::RecordsCatalogue;

/// VR3's and VR40's store half (H3): a source's "asked, none" is a `facts` row whose value is none, with its time, never an empty
/// list, and the holding reads it as no list. Red first: `facts.value` NOT NULL.
#[test]
fn asked_none_is_kept_with_its_time() {
    let cat = catalogue();
    let answered = judging_record(&cat, "Answered");
    cat.file().write_blocking(|cat_tx| cat.said(cat_tx, answered, "tracklist", "discogs", "", None, 1_772_539_200)).unwrap();
    let said = cat.facts_said(answered).unwrap();
    assert_eq!((said[0].value.as_deref(), said[0].at), (None, 1_772_539_200), "asked, none, with its time");
    judging_keep(&cat, answered, &Reference::new("musicbrainz", "release", "R7"), Some("files"), &salt(9));
    assert!(cat.lists_kept(answered).unwrap().iter().all(|l| l.reference.source != "discogs"), "never a list of 0 for Discogs");
    assert_eq!(of(&cat, answered).shortest, Some(9));
    let empty: i64 = cat.db().query_row("SELECT count(*) FROM facts WHERE value = ''", [], |r| r.get(0)).unwrap();
    assert_eq!(empty, 0, "never an empty string standing for none");
}
