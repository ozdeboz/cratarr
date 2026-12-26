//! The tests of catalogue's methods on the catalogue, moved with them.

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::catalogue::changed_files::testing::cat;
    use crate::catalogue_ext::CatalogueChanges;

    fn marked_now(cat: &Catalogue) -> Vec<(i64, String)> {
        let mut files = cat.changed_files().unwrap().files;
        files.sort();
        files
    }

    /// S4.14 (red first): every write a served row reads marks its file, whatever writes it; a track's change marks every file
    /// holding it; a placing marks every file under it; a write that changes nothing a row reads marks nothing; cleared up to a
    /// `seq`, a later mark stays.
    #[test]
    fn what_a_row_is_made_of_marks_its_file() {
        let cat = cat();
        let db = cat.db();
        db.execute_batch(
            "INSERT INTO tracks (id, born) VALUES (1, 0), (2, 0);
             INSERT INTO files (folder, rel, size, mtime, state, track) VALUES (0, 'A/x/1.flac', 1, 1, 1, 1), (0, 'A/x/2.flac', 1, 1, 1, 2), (0, 'B/1.flac', 1, 1, 1, 1);",
        )
        .unwrap();
        drop(db);
        let all = vec![(0, "A/x/1.flac".to_string()), (0, "A/x/2.flac".to_string()), (0, "B/1.flac".to_string())];
        assert_eq!(marked_now(&cat), all, "new files, and those holding the same track");
        let upto = cat.changed_files().unwrap().upto;
        cat.file().write_blocking(|cat_tx| cat.clear_changed(cat_tx, upto)).unwrap();
        assert!(marked_now(&cat).is_empty());

        let write = |sql: &str| cat.db().execute_batch(sql).unwrap();
        write("UPDATE files SET error = 'x' WHERE rel = 'A/x/2.flac'");
        assert!(marked_now(&cat).is_empty(), "what no row reads marks nothing");
        write("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, 'A/x/2.flac', 0, 'TITLE', 'title', 'Two')");
        assert_eq!(marked_now(&cat), vec![(0, "A/x/2.flac".to_string())], "a tag marks its file");
        write("INSERT INTO records (id, born) VALUES (7, 0); UPDATE tracks SET record = 7 WHERE id = 1");
        assert_eq!(marked_now(&cat), all, "a track's record marks every file holding it");
        let upto = cat.changed_files().unwrap().upto;
        write("INSERT INTO placements (folder, path, record, at) VALUES (0, 'A', 7, 0)");
        cat.file().write_blocking(|cat_tx| cat.clear_changed(cat_tx, upto)).unwrap();
        assert_eq!(marked_now(&cat), vec![(0, "A/x/1.flac".to_string()), (0, "A/x/2.flac".to_string())], "a placing marks what is under it, kept past an earlier clear");

        // A record's own data written outside a build marks every file of its tracks; what a build writes from the files does not.
        let clear = || {
            let upto = cat.changed_files().unwrap().upto;
            cat.file().write_blocking(|cat_tx| cat.clear_changed(cat_tx, upto)).unwrap();
        };
        let of_seven = vec![(0, "A/x/1.flac".to_string()), (0, "B/1.flac".to_string())];
        for (what, sql) in [
            ("a source's credit", "INSERT INTO credits (record, source, ref, n, name, word, at) VALUES (7, 'musicbrainz', '', 0, 'N', 'performer', 0)"),
            ("a fact", "INSERT INTO facts (record, fact, source, value, at) VALUES (7, 'year', 'musicbrainz', '1999', 0)"),
            ("a release picked", "INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES ('al-7', 'musicbrainz', 'release', 'r', 0, 'hand')"),
            ("an artist listed", "INSERT INTO record_artists (record, artist, position, how) VALUES (7, 1, 0, 'listing')"),
        ] {
            clear();
            write(sql);
            assert_eq!(marked_now(&cat), of_seven, "{what} marks the record's files");
        }
        clear();
        write("INSERT INTO record_artists (record, artist, position, how) VALUES (7, 2, 1, 'files'); DELETE FROM record_artists WHERE how = 'files'");
        write("INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES ('ar-7', 'musicbrainz', 'artist', 'a', 0, 'files')");
        assert!(marked_now(&cat).is_empty(), "the files' own credit, a build's, and an artist's reference mark nothing");
    }
}
