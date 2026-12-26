//! What the trait's methods from `store`'s `catalogue::record_log` read of their own file, as it held it.

#[cfg(test)]
use cratarr_store::catalogue::Catalogue;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discography_catalogue::{CatalogueOwed, CatalogueBandcampPages, CatalogueTracklists, CatalogueRecordRows};

    fn owed_now(cat: &Catalogue) -> Vec<(i64, crate::record_log::Now)> {
        let owed = cat.owed_records(100).unwrap();
        cat.file().write_blocking(|cat_tx| cat.owed_moved(cat_tx, &owed)).unwrap();
        owed.into_iter().map(|o| (o.record, o.now)).collect()
    }

    /// LV1 (the catalogue's writers): each change a record view shows owes its record, one row a record (its latest), by the
    /// tables' own triggers, whoever writes; a write that changes nothing owes nothing. Red first: no record kind, nothing owed
    /// (a view's change today is told by area, `changed { area }`, when its writer remembers to).
    #[test]
    fn every_change_a_record_shows_is_logged() {
        let cat = crate::discography_catalogue::testing::open_with_owed(None, Vec::new()).unwrap();
        let night_ferry = cat.record_for_tests("Night Ferry", 3);
        let other = cat.record_for_tests("Night Ferry (again)", 3);
        assert_eq!(owed_now(&cat), [(night_ferry, crate::record_log::Now::Changed), (other, crate::record_log::Now::Changed)], "made: owed");
        // The writers, each as the code writes it.
        type Writer<'a> = (&'a str, Box<dyn Fn(&Catalogue) + 'a>);
        let list = [cratarr_domain::facts::RefTrack { side: None, disc: 1, position: 1, title: "Pier".into(), length_ms: None, recording: None }];
        let writers: Vec<Writer> = vec![
            ("a copy added by a build", Box::new(|c: &Catalogue| c.copy_for_tests(night_ferry, cratarr_domain::ids::FolderKey::of_row(0)))),
            ("a file gone", Box::new(|c: &Catalogue| c.execute_for_tests(&format!("UPDATE files SET gone_at = 5 WHERE track IN (SELECT id FROM tracks WHERE record = {night_ferry})")))),
            ("a file back", Box::new(|c: &Catalogue| c.execute_for_tests(&format!("UPDATE files SET gone_at = NULL WHERE track IN (SELECT id FROM tracks WHERE record = {night_ferry})")))),
            (
                "its tags read again",
                Box::new(|c: &Catalogue| {
                    c.execute_for_tests(&format!(
                        "INSERT INTO tags (folder, rel, n, raw, name, value) SELECT folder, rel, 0, 'TITLE', 'title', 'Pier' FROM files WHERE track IN (SELECT id FROM tracks WHERE record = {night_ferry})"
                    ))
                }),
            ),
            ("MusicBrainz's year read again", Box::new(|c: &Catalogue| c.file().write_blocking(|cat_tx| c.said(cat_tx, night_ferry, "year", "musicbrainz", "release:R1", Some("2015"), 9)).unwrap())),
            ("a source's list read", Box::new(|c: &Catalogue| c.file().write_blocking(|cat_tx| c.set_reference_tracks(cat_tx, night_ferry, "discogs", &list)).unwrap())),
            ("the list that counts set by hand", Box::new(|c: &Catalogue| assert!(c.file().write_blocking(|cat_tx| c.set_counting(cat_tx, night_ferry, Some("discogs"), true)).unwrap()))),
            (
                "a reference kept",
                Box::new(|c: &Catalogue| {
                    c.execute_for_tests(&format!(
                        "INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES ('al-{night_ferry}', 'bandcamp', 'album', 'https://example.org/a', 1, 'hand')"
                    ))
                }),
            ),
            (
                "its Bandcamp page kept",
                Box::new(|c: &Catalogue| {
                    c.execute_for_tests(&format!(
                        "INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES ('al-{night_ferry}', 'bandcamp', 'album', 'https://quay.bandcamp.com/album/night-ferry', 1, 'hand')"
                    ))
                }),
            ),
            // CN4: its page's count, read: its Play row may change.
            ("its Bandcamp page read", Box::new(|c: &Catalogue| c.file().write_blocking(|cat_tx| c.keep_bandcamp_page(cat_tx, "https://quay.bandcamp.com/album/night-ferry", 0, 1)).unwrap())),
            ("its Bandcamp page read again, a track to hear", Box::new(|c: &Catalogue| c.file().write_blocking(|cat_tx| c.keep_bandcamp_page(cat_tx, "https://quay.bandcamp.com/album/night-ferry", 1, 2)).unwrap())),
            ("a retirement", Box::new(|c: &Catalogue| c.execute_for_tests(&format!("UPDATE records SET retired_at = 7 WHERE id = {night_ferry}")))),
        ];
        for (what, write) in &writers {
            write(&cat);
            assert_eq!(owed_now(&cat), [(night_ferry, crate::record_log::Now::Changed)], "{what}: its record owed, once");
        }
        // A pass that leaves its rows as they were owes nothing.
        cat.execute_for_tests(&format!(
            "UPDATE files SET gone_at = gone_at, size = size WHERE track IN (SELECT id FROM tracks WHERE record = {night_ferry}); UPDATE records SET title = title"
        ));
        assert!(owed_now(&cat).is_empty(), "nothing changed, nothing owed");
        // Many writes before a move: one row a record.
        for year in 2000..2010 {
            cat.file().write_blocking(|cat_tx| cat.said(cat_tx, night_ferry, "year", "discogs", "", Some(&year.to_string()), year)).unwrap();
        }
        assert_eq!(owed_now(&cat), [(night_ferry, crate::record_log::Now::Changed)]);
        // The fold merging the other into it: the other merged (where it went), it changed (the tracks it took).
        cat.execute_for_tests(&format!("UPDATE tracks SET record = {night_ferry} WHERE record = {other}; UPDATE records SET merged_into = {night_ferry} WHERE id = {other}"));
        let mut moved = owed_now(&cat);
        moved.sort_by_key(|(r, _)| *r);
        assert_eq!(moved, [(night_ferry, crate::record_log::Now::Changed), (other, crate::record_log::Now::Merged { into: night_ferry })]);
        // Forgotten (retention, RT01): no row.
        cat.execute_for_tests(&format!("DELETE FROM records WHERE id = {other}"));
        assert_eq!(owed_now(&cat), [(other, crate::record_log::Now::Forgotten)]);
    }

    /// LV10 (kind 3): a crash after the catalogue committed a change and before its row was moved: what was owed is owed at the next
    /// start. A row owed again after it was read stays owed when the read rows are moved. Red first: no owed rows.
    #[test]
    fn an_owed_row_is_logged_after_a_crash() {
        let dir = std::env::temp_dir().join(format!("cratarr-owed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("catalogue.sqlite");
        let night_ferry = {
            let cat = crate::discography_catalogue::testing::open_with_owed(Some(&file), Vec::new()).unwrap();
            let r = cat.record_for_tests("Night Ferry", 2);
            let all = cat.owed_records(10).unwrap();
            cat.file().write_blocking(|cat_tx| cat.owed_moved(cat_tx, &all)).unwrap();
            cat.copy_for_tests(r, cratarr_domain::ids::FolderKey::of_row(0));
            // The commit made; the move cut off: the server dies here.
            r
        };
        let cat = crate::discography_catalogue::testing::open_with_owed(Some(&file), Vec::new()).unwrap();
        let owed = cat.owed_records(10).unwrap();
        assert_eq!(owed.iter().map(|o| o.record).collect::<Vec<_>>(), [night_ferry], "owed still, for the start to move");
        // Read for a move, then written again before the move ends: it stays owed.
        cat.file().write_blocking(|cat_tx| cat.said(cat_tx, night_ferry, "year", "musicbrainz", "release:R1", Some("2014"), 1)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.owed_moved(cat_tx, &owed)).unwrap();
        assert_eq!(cat.owed_records(10).unwrap().iter().map(|o| o.record).collect::<Vec<_>>(), [night_ferry], "owed anew, moved again");
        drop(cat);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// LV1's Never: no writer logs a record by hand. The change log's record rows come from the owed rows' one mover
    /// (`log::RecordLog`) and the user data's own triggers.
    #[test]
    fn no_record_writer_logs_by_hand() {
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut found = Vec::new();
        // Every crate's production code, the module tree's (`code::walk`).
        for (path, code) in cratarr_test_utils::code::walk(&crates).unwrap() {
            if code.contains(" log_for_everyone(ud_tx") || code.contains(".owed_moved(") {
                found.push(path.strip_prefix(&crates).unwrap().display().to_string().replace('\\', "/"));
            }
        }
        found.sort();
        assert_eq!(found, ["discography/src/log.rs"], "one mover");
    }
}
