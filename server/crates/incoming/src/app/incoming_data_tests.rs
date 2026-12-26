//! The tests moved with the methods of `incoming_data`.

#[cfg(test)]
mod userdata {
    use cratarr_store::userdata::parts::annotations::NO_FOLDER;
    use cratarr_store::userdata::testing::{opened_after, review};
    use cratarr_store::userdata::UserData;
    use crate::app::incoming_data::IncomingData;

    /// Keyed by record, a new Incoming copy of a kept record reads "was promoted already" and can never be reviewed (Q24).
    #[test]
    fn a_review_is_of_the_copy_that_waited() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.set_review(ud_tx, &review(2, "promoted", 10))).unwrap();
        assert_eq!(u.review("al-1", Some(cratarr_domain::ids::FolderKey::of_row(2))).unwrap().map(|r| r.state).as_deref(), Some("promoted"));
        assert!(u.review("al-1", Some(cratarr_domain::ids::FolderKey::of_row(3))).unwrap().is_none(), "another Incoming's copy is unreviewed");
        u.file().write_blocking(|ud_tx| u.set_review(ud_tx, &review(3, "rejected", 20))).unwrap();
        assert_eq!(u.review("al-1", Some(cratarr_domain::ids::FolderKey::of_row(2))).unwrap().map(|r| r.state).as_deref(), Some("promoted"), "each keeps its own");
        assert_eq!(u.review("al-1", None).unwrap().map(|r| r.state).as_deref(), Some("rejected"), "with none waiting, the last word");
        u.file().write_blocking(|ud_tx| u.clear_review(ud_tx, "al-1", cratarr_domain::ids::FolderKey::of_row(3))).unwrap();
        assert!(u.review("al-1", Some(cratarr_domain::ids::FolderKey::of_row(3))).unwrap().is_none());
        assert!(u.review("al-1", Some(cratarr_domain::ids::FolderKey::of_row(2))).unwrap().is_some(), "the other copy's stands");
    }

    /// What was heard is of one copy's files: a new copy of the record has not been heard. From before copies, it goes for any.
    #[test]
    fn what_was_heard_is_of_the_copy_heard() {
        let (u, dir, _) = opened_after(
            "heard",
            "DROP TABLE intake_heard;
             CREATE TABLE intake_heard (album TEXT PRIMARY KEY, at INTEGER NOT NULL, heard TEXT NOT NULL) WITHOUT ROWID;
             INSERT INTO intake_heard VALUES ('al-old', 1, 'then');",
        );
        assert_eq!(u.intake_heard("al-old", Some(cratarr_domain::ids::FolderKey::of_row(4))).unwrap(), Some((1, "then".to_string())));
        u.file().write_blocking(|ud_tx| u.set_intake_heard(ud_tx, "al-1", Some(cratarr_domain::ids::FolderKey::of_row(2)), 5, "mp3s")).unwrap();
        assert_eq!(u.intake_heard("al-1", Some(cratarr_domain::ids::FolderKey::of_row(2))).unwrap(), Some((5, "mp3s".to_string())));
        assert_eq!(u.intake_heard("al-1", Some(cratarr_domain::ids::FolderKey::of_row(3))).unwrap(), None, "another copy is not heard yet");
        u.file().write_blocking(|ud_tx| u.set_intake_heard(ud_tx, "al-1", Some(cratarr_domain::ids::FolderKey::of_row(3)), 6, "flacs")).unwrap();
        assert_eq!(u.intake_heard("al-1", Some(cratarr_domain::ids::FolderKey::of_row(2))).unwrap(), Some((5, "mp3s".to_string())), "each its own");
        assert_eq!(u.intake_heard("al-1", None).unwrap(), Some((6, "flacs".to_string())), "with none named, the last heard");
        drop(u);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A database from before copies: its reviews stand for the whole record, and the table takes more than one per record.
    #[test]
    fn a_review_from_before_copies_goes_for_any_copy() {
        let (u, dir, file) = opened_after(
            "review",
            "DROP TABLE album_review;
             CREATE TABLE album_review (album TEXT PRIMARY KEY, base TEXT NOT NULL, state TEXT NOT NULL, at INTEGER NOT NULL, undo TEXT, name TEXT NOT NULL, album_artist TEXT NOT NULL);
             CREATE INDEX album_review_by_base ON album_review (base);
             INSERT INTO album_review VALUES ('al-1', 'base', 'rejected', 5, 'u', 'A', 'B');",
        );
        assert_eq!(u.review("al-1", Some(cratarr_domain::ids::FolderKey::of_row(7))).unwrap().map(|r| (r.folder.number(), r.state, r.undo)), Some((NO_FOLDER, "rejected".to_string(), Some("u".to_string()))));
        u.file().write_blocking(|ud_tx| u.set_review(ud_tx, &review(7, "promoted", 9))).unwrap();
        assert_eq!(u.review("al-1", Some(cratarr_domain::ids::FolderKey::of_row(7))).unwrap().map(|r| r.state).as_deref(), Some("promoted"), "said since, of this copy");
        drop(u);
        UserData::open(Some(&file)).unwrap();
        std::fs::remove_dir_all(&dir).ok();
    }
}
