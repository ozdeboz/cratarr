//! ENT.14 (e), run 3a-5: an artist's list rows, their own store. The Discogs typing pass keeps a row, never a record.

use std::collections::BTreeSet;

use cratarr_store::catalogue::Catalogue;
use cratarr_discography::discography_catalogue::records::Listing;
use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_discography::discography_catalogue::CatalogueArtistLists;
use crate::app::records_catalogue::RecordsCatalogue;

fn count(cat: &Catalogue, sql: &str) -> i64 {
    cat.db().query_row(sql, [], |r| r.get(0)).unwrap()
}

fn artist(cat: &Catalogue, name: &str) -> i64 {
    let db = cat.db();
    db.execute("INSERT INTO artists (born, name, key) VALUES (1, ?1, lower(?1))", [name]).unwrap();
    db.last_insert_rowid()
}

/// A1.1.2 with ENT.14 (e): a Discogs master typed an album of the artist's own is a row of their Discogs list, never a record or a
/// credit; "Not in your library" lists it with no record.
#[test]
fn a_typed_master_is_a_row_not_a_record() {
    let cat = Catalogue::open(None).unwrap();
    let kite = artist(&cat, "Kite Theory");
    let rows = vec![Listing { title: "Undertow".into(), artist: "Kite Theory".into(), year: Some(2019), refs: vec![Ref::new("discogs", "master", "3001")], ..Listing::default() }];
    assert!(cat.file().write_blocking(|cat_tx| cat.discogs_own(cat_tx, cratarr_domain::ids::ArtistId::from_raw(kite), rows, 1, Some(&BTreeSet::new()))).unwrap().is_empty(), "untyped: set aside");
    let before = (count(&cat, "SELECT count(*) FROM records"), count(&cat, "SELECT count(*) FROM record_artists"));
    cat.file().write_blocking(|cat_tx| cat.master_typed(cat_tx, 3001, Some(Some("album".into())), 10)).unwrap();
    assert_eq!((count(&cat, "SELECT count(*) FROM records"), count(&cat, "SELECT count(*) FROM record_artists")), before, "no record, no credit");
    let kept: Vec<(String, Option<String>)> = cat.artist_rows(cratarr_domain::ids::ArtistId::from_raw(kite)).unwrap().into_iter().map(|r| (r.title, r.kind)).collect();
    assert_eq!(kept, vec![("Undertow".to_string(), Some("album".to_string()))], "a row of their Discogs list");
}
