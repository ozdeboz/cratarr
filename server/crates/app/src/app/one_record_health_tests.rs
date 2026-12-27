//! One record's own Health (`Checks::record_health`) beside the report's: the same words, read of that record alone (0.20.2; ten asked
//! about at once held ten whole libraries beside a build).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use cratarr_base::app::base_data::BaseData;
use cratarr_catalogue::catalogue_ext::CatalogueFolders;
use cratarr_discography::discography_data::{UserDataOverrides, UserDataReleaseMatches};
use cratarr_domain::ids::AccountId;
use cratarr_domain::issues::{NO_LIST_AGREES, NO_REFERENCE};
use cratarr_domain::serve::who::{Acting, Scope};
use cratarr_health::app::health::{files_wrong, record};

use super::filter_builds_tests::{app_on, fixture_app};

/// A finding of the report a record's own Health has too: its files' sound, Incoming's, and its issues.
fn a_records(key: &str) -> bool {
    key.starts_with("library:") || key.starts_with("incoming:") || ["files:length-misread", "files:length-guessed", "files:cut-short", "files:sound-breaks"].contains(&key)
}

/// `v` without each item's type, which the report gives its items and `record` alone does not.
fn untyped(mut v: serde_json::Value) -> serde_json::Value {
    fn strip(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Object(o) => {
                o.retain(|k, _| k != "album_type" && k != "album_secondary");
                o.values_mut().for_each(strip);
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(strip),
            _ => {}
        }
    }
    strip(&mut v);
    v
}

/// The folder of the album named `title` under `library`, as the layout made it.
fn folder_of(library: &Path, title: &str) -> PathBuf {
    let under = |dir: &Path| std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).collect::<Vec<_>>();
    let named = |p: &PathBuf| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(title));
    under(library).iter().filter(|p| p.is_dir()).flat_map(|p| under(p)).find(named).unwrap_or_else(|| panic!("{title} is not under {}", library.display()))
}

/// The album in `from` once more in `to`, as `title` where one is given, of the MusicBrainz release `release` where one is.
fn pressed(from: &Path, to: &Path, title: Option<&str>, release: Option<&str>) {
    use lofty::tag::ItemKey;
    std::fs::create_dir_all(to).unwrap();
    for file in std::fs::read_dir(from).unwrap().flatten() {
        let copy = to.join(file.file_name());
        std::fs::copy(file.path(), &copy).unwrap();
        if copy.extension().is_some_and(|x| x == "flac" || x == "mp3") {
            let named = |t: &mut lofty::tag::Tag| {
                for (key, value) in [(ItemKey::AlbumTitle, title), (ItemKey::MusicBrainzReleaseId, release)] {
                    if let Some(value) = value {
                        t.insert_text(key, value.into());
                    }
                }
            };
            cratarr_file_changes::retag::rewrite(&cratarr_base::turn::Turn::for_tests(), &copy, named, |_| Ok(())).unwrap();
        }
    }
}

/// What is said of a record: each finding's key with each of its lines.
fn said(health: &serde_json::Value) -> BTreeSet<(String, String)> {
    let lines = |f: &serde_json::Value| {
        let key = f["key"].as_str().unwrap().to_string();
        f["items"].as_array().unwrap().iter().map(|i| (key.clone(), i["line"].as_str().unwrap_or_default().to_string())).collect::<Vec<_>>()
    };
    health["findings"].as_array().unwrap().iter().flat_map(lines).collect()
}

fn account(name: &str, admin: bool) -> Acting {
    Acting::Account { account: AccountId::from_raw(name), admin, scope: Scope::Full, home: true }
}

/// Every record of the layout (two main libraries, Incoming, ann's own music and bob's) has the Health the whole library's report gives
/// it, word for word, whoever asks: Cratarr itself, root, ann and bob. What the layout is for is in the report's answer first, each case
/// by its own finding, so the sameness is of something said: a record waiting in Incoming beside a kept copy; one waiting there that
/// pairs with ANOTHER record's copy in a main library, naming that copy; one waiting beside bob's own copy of it alone; one short of a
/// track; one with a damaged file; one whose sound ends early; one whose genres a hand set to none, and one with Last.fm's words, each
/// with a twin that has not and is said otherwise. A copy waiting whose tracks are another record's in bob's own music pairs with
/// nothing, whoever asks (RF2: a main library's copy alone).
#[tokio::test(flavor = "multi_thread")]
async fn a_records_own_health_is_what_the_whole_library_says_of_it() {
    let _state = cratarr_records::app::references::TestState::set().await;
    let root = cratarr_catalogue::tags::fixtures::dir("one-records-health");
    let layout = crate::fixtures::Layout::of(&root.join("library"));
    crate::fixtures::make_layout(&root.join("library")).unwrap();
    let release = |n: u32| format!("00000000-0000-4000-8000-000000000{n}");
    // Two Pressings once more, of a third release: a record of its own, whole in Incoming alone, its tracks Music's.
    let pressing = folder_of(&layout.main, "Two Pressings");
    pressed(&pressing, &layout.incoming.join("Third").join("Two Pressings"), None, Some(&release(901)));
    // Bob's own music and Incoming: one record in both, and two records of one tracklist, one in each.
    let bobs = layout.own.join("bob").join("Pressed");
    pressed(&pressing, &bobs.join("Bobs Record"), Some("Bobs Record"), Some(&release(902)));
    pressed(&pressing, &layout.incoming.join("Pressed").join("Bobs Record"), Some("Bobs Record"), Some(&release(902)));
    pressed(&pressing, &bobs.join("Bobs Pressing"), Some("Bobs Pressing"), Some(&release(903)));
    pressed(&pressing, &layout.incoming.join("Pressed").join("Bobs Pressing"), Some("Bobs Pressing"), Some(&release(904)));
    let app = app_on(&root, &[(&layout.main, "main"), (&layout.second, "main"), (&layout.incoming, "incoming")], Some((&layout.own, &["ann", "bob"]))).await;
    let served = app.served.clone().unwrap();
    let (library, catalogue, userdata) = (served.library.clone(), served.catalogue().clone(), served.userdata.clone());
    let changed = |sql: &str| assert!(catalogue.db_for_tests().execute(sql, []).unwrap() > 0, "{sql}");
    changed("UPDATE files SET issue = 'damaged_tag', issue_detail = 'cut off' WHERE rel LIKE '%Tide Tables%' AND rel LIKE '%Neap%'");
    changed("UPDATE files SET duration_ms = 60000 WHERE rel LIKE '%Both Shores%'");
    changed("INSERT OR REPLACE INTO analysis (folder, rel, size, mtime, version, duration_secs, analysed_at, complete) SELECT folder, rel, size, mtime, 1, 40.0, 1, 1 FROM files WHERE rel LIKE '%Both Shores%'");
    // The record of the copy under `dir`, a folder of one of the libraries.
    let held = |under: &Path| {
        let (folder, dir) = catalogue.folders().0.iter().find_map(|(folder, path)| Some((*folder, under.strip_prefix(path).ok()?.to_string_lossy().into_owned()))).unwrap_or_else(|| panic!("no library holds {}", under.display()));
        (library.album_in(folder, &dir).unwrap().unwrap_or_else(|| panic!("no record in {}", under.display())), dir)
    };
    let (pressings, pressing_dir) = held(&pressing);
    let third = held(&layout.incoming.join("Third").join("Two Pressings")).0;
    let (bobs_record, bobs_dir) = held(&bobs.join("Bobs Record"));
    let apart = held(&layout.incoming.join("Pressed").join("Bobs Pressing")).0;
    let (shores, tide) = (held(&folder_of(&layout.main, "Both Shores")).0, held(&folder_of(&layout.main, "Tide Tables")).0);
    let short = held(&folder_of(&layout.main, "Long Cut")).0;
    // Each with its twin, which has no such row.
    let (by_hand, by_files) = (held(&folder_of(&layout.main, "Two Rooms")).0, held(&folder_of(&layout.main, "Night Walks")).0);
    let (known, unknown) = (held(&folder_of(&layout.second, "Far Bank")).0, held(&folder_of(&layout.second, "Bonus Round")).0);
    assert_ne!(third, pressings, "the third pressing is a record of its own");
    assert_eq!(held(&layout.incoming.join("Pressed").join("Bobs Record")).0, bobs_record, "one record, bob's own and Incoming's");
    assert_ne!(held(&bobs.join("Bobs Pressing")).0, apart, "two records of one tracklist");
    userdata.file().write_blocking(|tx| userdata.set_overrides(tx, std::slice::from_ref(&by_hand), &[("genres".to_string(), Some(serde_json::json!([])))], 2)).unwrap();
    let word = cratarr_store::userdata::words::RawWord { word: "idm".into(), kind: "tag".into(), weight: 1.0 };
    userdata.file().write_blocking(|tx| userdata.set_words(tx, &format!("album:{known}"), "lastfm", &[word], true, 1)).unwrap();
    let lacks = cratarr_domain::incomplete::Incomplete { of: 3, has: 2, release: "Long Cut, 2020, CD".into(), release_group: None, release_id: None, missing: vec![(1, 3, "Coda".into())], length_ms: None, longest_ms: None };
    userdata.file().write_blocking(|tx| userdata.set_album_complete(tx, &short, Some(&serde_json::to_string(&lacks).unwrap()), Some(1), 1)).unwrap();

    let mut records: Vec<String> = library.every_album_years().unwrap().into_keys().collect();
    records.sort();
    assert!(records.len() > 20, "the layout's records: {}", records.len());
    let mut whole: Vec<BTreeMap<String, serde_json::Value>> = Vec::new();
    let everyone = [Acting::Cratarr, account("root", true), account("ann", false), account("bob", false)];
    for who in &everyone {
        let found: Vec<_> = app.health_report(who).await.findings.into_iter().filter(|f| a_records(&f.key)).collect();
        let of = |id: &String| untyped(serde_json::to_value(record(&found, &("cratarr".into(), id.clone()), &files_wrong(&library, &catalogue, id).unwrap())).unwrap());
        whole.push(records.iter().map(|id| (id.clone(), of(id))).collect());
    }
    for (who, whole) in everyone.iter().zip(&whole) {
        let line = |id: &String, key: &str| said(&whole[id]).into_iter().filter(|(k, _)| k == key).map(|(_, line)| line).collect::<Vec<_>>();
        for (case, id, key) in [
            ("a copy waiting beside a kept one", &shores, "incoming:duplicates"),
            ("sound that ends early", &shores, "files:sound-breaks"),
            ("a record short of a track", &short, "library:incomplete"),
        ] {
            assert!(!line(id, key).is_empty(), "{case}, for {who:?}: {}", whole[id]);
        }
        assert!(whole[&tide].to_string().contains("Neap"), "the damaged file, for {who:?}: {}", whole[&tide]);
        let paired = [line(&third, "incoming:duplicates"), line(&third, "incoming:upgrades")].concat();
        assert!(paired.iter().any(|l| l.contains(&format!("as {pressing_dir}"))), "the third pressing names the other record's copy, for {who:?}: {}", whole[&third]);
        assert_eq!((line(&by_hand, "library:genre").len(), line(&by_files, "library:genre").len()), (1, 0), "no genre by the hand's list, one by the files', for {who:?}");
        assert_eq!((line(&known, "library:references"), line(&unknown, "library:references")), (vec![NO_LIST_AGREES.to_string()], vec![NO_REFERENCE.to_string()]), "Last.fm's words, and none, for {who:?}");
        // Bob's library is named to everyone, by decision (0101 point 6: no private own music; another's goes by its owner).
        let beside = [line(&bobs_record, "incoming:duplicates"), line(&bobs_record, "incoming:upgrades")].concat();
        assert!(beside.iter().any(|l| l.contains(&format!("as {bobs_dir}"))), "beside bob's own copy, for {who:?}: {}", whole[&bobs_record]);
        assert!(!said(&whole[&apart]).iter().any(|(key, _)| ["incoming:duplicates", "incoming:upgrades"].contains(&key.as_str())), "bob's own copy of another record pairs with none, for {who:?}: {}", whole[&apart]);
    }
    for (who, whole) in everyone.iter().zip(&whole) {
        for id in &records {
            let own = untyped(serde_json::to_value(app.record_health("cratarr", id, who).await.unwrap()).unwrap());
            assert_eq!(own, whole[id], "{id} for {who:?}");
        }
    }
    std::fs::remove_dir_all(&root).ok();
}

/// One record's Health reads that record alone, by what the stores and the kept list count: no statement steps through a table as long as
/// the library, and of the list its own entry alone is handed out. Ten asked about at once beside a build held ten whole libraries.
/// The user data and the catalogue hold a row of each kind for every record, so a whole read of one counts. Not counted: a statement that
/// gives the number of rows (the stamp by which the kept facts are known to stand), and the entries Incoming's own list copies.
#[tokio::test(flavor = "multi_thread")]
async fn a_records_own_health_reads_no_whole_library() {
    let app = fixture_app("one-records-health-read").await;
    let served = app.served.clone().unwrap();
    let (library, userdata) = (served.library.clone(), served.userdata.clone());
    let records: Vec<String> = library.every_album_years().unwrap().into_keys().collect();
    assert!(records.len() >= 10, "the library's records: {}", records.len());
    userdata.file().write_blocking(|tx| userdata.set_overrides(tx, &records, &[("genres".to_string(), Some(serde_json::json!(["Electronic"])))], 2)).unwrap();
    for id in &records {
        let word = cratarr_store::userdata::words::RawWord { word: "idm".into(), kind: "tag".into(), weight: 1.0 };
        userdata.file().write_blocking(|tx| userdata.set_words(tx, &format!("album:{id}"), "lastfm", &[word], true, 1)).unwrap();
        userdata.file().write_blocking(|tx| userdata.set_album_complete(tx, id, None, Some(1), 1)).unwrap();
    }
    for row_each in [
        "INSERT OR REPLACE INTO analysis (folder, rel, size, mtime, version, duration_secs, analysed_at, complete) SELECT folder, rel, size, mtime, 1, 3.0, 1, 1 FROM files",
        "INSERT OR REPLACE INTO \"references\" (subject, source, kind, value, at, how) SELECT 'al-' || id, 'discogs', 'release', 'one-' || id, 1, 'link' FROM records",
        "INSERT OR REPLACE INTO reference_tracks (record, source, kind, value, tracks, at) SELECT id, 'discogs', 'release', 'one-' || id, '[]', 1 FROM records",
        "INSERT OR REPLACE INTO facts (record, fact, source, ref, value, at) SELECT id, 'year', 'discogs', 'one-' || id, '2012', 1 FROM records",
        "INSERT OR REPLACE INTO record_covers (record, bytes, mime, source, at, how) SELECT id, x'00', 'image/jpeg', 'files', 1, 'picked' FROM records",
    ] {
        assert!(served.catalogue().db_for_tests().execute(row_each, []).unwrap() >= records.len(), "{row_each}");
    }
    let who = account("root", true);
    // Once before the count: the list is read from the library when it is first asked for, and kept.
    app.record_health("cratarr", &records[0], &who).await.unwrap();
    let handed = app.collection.handed_for_tests();
    let whole_read = |(sql, rows): &(String, usize)| *rows + 1 >= records.len() && !sql.starts_with("SELECT count(*)");
    let mut whole: Vec<String> = Vec::new();
    for store in [library.library_file(), userdata.file().store()] {
        let fence = store.fence_for_tests(cratarr_core::db::fence::Fence::default());
        app.record_health("cratarr", &records[0], &who).await.unwrap();
        whole.extend(fence.seen().scanned.into_iter().filter(whole_read).map(|(sql, rows)| format!("{rows} rows: {sql}")));
    }
    let fence = served.catalogue().fence_for_tests(cratarr_core::db::fence::Fence::default());
    app.record_health("cratarr", &records[0], &who).await.unwrap();
    whole.extend(fence.seen().scanned.into_iter().filter(whole_read).map(|(sql, rows)| format!("{rows} rows: {sql}")));
    drop(fence);
    assert_eq!((app.collection.handed_for_tests() - handed, whole), (3, Vec::new()), "asked three times: its own entry each time, and no table read whole");
}
