//! `labels`' tests that read a record's page, moved up out of records for the split's phase 2: About's chips as the page
//! shows a record's labels (`playing::record_labels_shown_for_tests`), and two releases of one master opened through their
//! pages (`playing::page_at`). Both sit above records. Their bodies are as they were; `super::super::moment` is named from
//! the crate.

use cratarr_records::app::labels::about;
use cratarr_store::catalogue::Catalogue;

/// A2.5.1, A2.5.2: About shows a label once. Discogs names Traum Schallplatten (2880) twice, once per catalogue number: one chip,
/// "TRAUM CD21, TRAUM SCHALLPLATTEN CD21". Two labels of one name with two Discogs ids: two chips. An entry with no id beside one
/// with an id of the same bare key: one, the id's. A record tied to one label with two catalogue numbers: one, both numbers.
#[test]
fn about_shows_a_label_once_with_its_catalogue_numbers() {
    let cat = Catalogue::open(None).unwrap();
    let l = |name: &str, catno: Option<&str>, id: Option<u64>| cratarr_records::app::discogs::Label { name: name.into(), catno: catno.map(str::to_string), id, namesake: false };
    let traum = [l("Traum Schallplatten", Some("TRAUM CD21"), Some(2880)), l("Traum Schallplatten", Some("TRAUM SCHALLPLATTEN CD21"), Some(2880))];
    let shown = about(&cat, &traum, &[]).unwrap();
    assert_eq!(shown.len(), 1, "one chip: {shown:?}");
    assert_eq!(shown[0].catno.as_deref(), Some("TRAUM CD21, TRAUM SCHALLPLATTEN CD21"));
    let two = about(&cat, &[l("Source", Some("A"), Some(1)), l("Source", Some("B"), Some(2))], &[]).unwrap();
    assert_eq!(two.len(), 2, "two ids: two labels");
    let one = about(&cat, &[l("Warp", Some("W1"), None), l("Warp Records", Some("W2"), Some(23528))], &[]).unwrap();
    assert_eq!(one.len(), 1, "no id beside an id of the same bare key: one");
    assert_eq!(one[0].reference.as_ref().map(|r| r.id.as_str()), Some("23528"), "the id's");
    assert_eq!(one[0].catno.as_deref(), Some("W1, W2"));
    let mb = [cratarr_records::app::discogs::MbLabel { name: "Warp Records Ltd.".into(), mbid: "00000000-0000-4000-8000-000000000909".into(), catno: None }];
    assert_eq!(about(&cat, &[l("Warp", None, Some(23528))], &mb).unwrap().len(), 1, "MusicBrainz's of the same bare key: not again");
    assert_eq!(crate::app::playing::record_labels_shown_for_tests(&cat), (1, Some("TRAUM CD21, TRAUM SCHALLPLATTEN CD21".to_string())), "a record's: one, both numbers");
}
