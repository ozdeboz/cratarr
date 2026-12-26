//! `labels`' tests that read a record's page, moved up out of records for the split's phase 2: About's chips as the page
//! shows a record's labels (`playing::record_labels_shown_for_tests`), and two releases of one master opened through their
//! pages (`playing::page_at`). Both sit above records. Their bodies are as they were; `super::super::moment` is named from
//! the crate.

use std::sync::Arc;
use cratarr_records::{app::labels::testing::discogs_row, app::labels::testing::open_row};
use cratarr_store::catalogue::Catalogue;
use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_domain::ids::served as ids;
use cratarr_discography::discography_catalogue::{CatalogueLabels, CatalogueReferences, CatalogueTracklists, CatalogueRecordRows};

/// F15.1: a label's kept Discogs rows "Two Rooms" by Glass Harbour, releases 3600001 and 3600002, no master on the rows; each
/// release's read names master 5000001. Each row opened, each page's read settled: one live record holding both releases and the
/// master (`link`), the second open's id answering as the first's, one Discogs list kept (the first's), and the memory holding
/// both releases' master. Under the one test lock (`TestState`), as every test whose page reads ask a source: other tests switch
/// Discogs off for a while, and the switches are the whole process's.
#[tokio::test]
async fn two_releases_of_one_master_become_one_record_once_the_master_is_known() {
    // Under the one test lock, as every page read's test (Y12): the read keys its job by the record (`al-<n>`, which every
    // test's catalogue numbers from 1, on the process's one runner) and asks the process-wide switches, so a peer's read of its
    // own record 2 found this one "running already" and the second's read never ran (the whole run's load).
    let _state = cratarr_records::app::references::TestState::set().await;
    let cat = Arc::new(Catalogue::open(None).unwrap());
    let label = cat.file().write_blocking(|cat_tx| cat.label_for(cat_tx, "Low Tide Records")).unwrap();
    let rows = [discogs_row("3600001", "Two Rooms", "Glass Harbour", "LTR-21"), discogs_row("3600002", "Two Rooms", "Glass Harbour", "LTR-22")];
    cat.file().write_blocking(|cat_tx| cat.keep_label_rows(cat_tx, label, "discogs", &rows, None, true, 1)).unwrap();
    let read = |r: Ref| {
        let track = |n: u32, t: &str| cratarr_domain::facts::RefTrack { side: None, disc: 1, position: n, title: t.into(), length_ms: Some(200_000), recording: None };
        let more = cratarr_records::app::references::ReadMore { also: vec![Ref::new("discogs", "master", "5000001")], ..Default::default() };
        std::future::ready(Ok(Some((vec![track(1, &format!("Lamplight {}", r.value)), track(2, "Morning")], None, more))))
    };
    let t = cratarr_core::app::moment::now_secs();
    let first = open_row(&cat, label, &rows[0]);
    crate::app::app_catalogue::testing::open_at(&cat, first, t, read).await.unwrap();
    cratarr_records::app::references::page_read_settled(&cat, first).await;
    let second = open_row(&cat, label, &rows[1]);
    assert_ne!(second, first, "unknown at the open: a record of its own");
    crate::app::app_catalogue::testing::open_at(&cat, second, t, read).await.unwrap();
    cratarr_records::app::references::page_read_settled(&cat, second).await;
    assert_eq!(cat.record(second).unwrap().unwrap().id, first, "the second answers as the first");
    let held: Vec<(String, String, String)> = cat.references_of(&ids::record(first)).unwrap().into_iter().filter(|(r, _)| r.source == "discogs").map(|(r, row)| (r.kind, r.value, row.how)).collect();
    for (kind, value) in [("release", "3600001"), ("release", "3600002"), ("master", "5000001")] {
        assert!(held.iter().any(|(k, v, _)| k == kind && v == value), "holds {kind} {value}: {held:?}");
    }
    assert!(held.iter().any(|(k, v, how)| k == "master" && v == "5000001" && how == "link"), "the master by `link`");
    let lists = cat.reference_tracks(first).unwrap();
    // VR7 (b), VR41 (OQ-VR-5 (b), changed by design): one list per release, the two releases' both kept on the merged record.
    assert_eq!(lists.iter().filter(|(s, _)| s == "discogs").count(), 2, "one Discogs list a release");
    assert!(lists.iter().any(|(s, l)| s == "discogs" && l.first().is_some_and(|t| t.title == "Lamplight 3600001")), "the first's");
    let remembered: i64 = cat.db_for_tests().query_row("SELECT count(*) FROM discogs_masters WHERE master = 5000001 AND release IN (3600001, 3600002)", [], |r| r.get(0)).unwrap();
    assert_eq!(remembered, 2, "the memory holds both releases' master");
    let live: i64 = cat.db_for_tests().query_row("SELECT count(*) FROM records WHERE merged_into IS NULL AND id IN (?1, ?2)", rusqlite::params![first, second], |r| r.get(0)).unwrap();
    assert_eq!(live, 1, "never two live records of one master");
}
