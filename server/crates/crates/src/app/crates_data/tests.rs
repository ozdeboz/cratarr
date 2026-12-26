//! The tests of crates's methods on the user data, moved with them.

#[cfg(test)]
mod userdata {
    use cratarr_domain::ids::AccountId;
    use rusqlite::Connection;
    use cratarr_store::userdata::testing::{ANNOTATION_BEFORE, fresh};
    use cratarr_store::userdata::UserData;
    use cratarr_listening::app::listening_data::UserDataLeftOut;
    use crate::app::crates_data::CratesData;

    #[test]
    fn a_user_data_file_from_before_gets_the_everywhere_list() {
        let (dir, file) = fresh("excluded-artists");
        // A file as one was before the list (the annotation table only).
        let old = Connection::open(&file).unwrap();
        old.execute_batch(ANNOTATION_BEFORE).unwrap();
        let had = |c: &Connection| c.prepare("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'excluded_artist'").unwrap().exists([]).unwrap();
        assert!(!had(&old));
        drop(old);
        let u = UserData::open(Some(&file)).unwrap();
        assert!(had(&u.db()), "the table, empty");
        assert!(u.excluded_artists(&AccountId::from_raw("me")).unwrap().is_empty());
        u.file().write_blocking(|ud_tx| u.exclude_artist(ud_tx, &AccountId::from_raw("me"), "beck", "Beck")).unwrap();
        drop(u);
        // Opened again: kept, nothing made twice.
        let u = UserData::open(Some(&file)).unwrap();
        assert_eq!(u.excluded_artist_list(&AccountId::from_raw("me")).unwrap().len(), 1);
        drop(u);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // SE1 (SCENARIOS-S3: writes only inside `write(|tx| …)`, atomic by construction): a write stopped part-way (the fault
    // hook failing its second write statement) leaves nothing changed. One red per kind SE1's map found here.

    /// A change and its log entry (`exclude_artist`: the exclusion, then its `change_log` row). RED before SE1: the
    /// exclusion stands without its entry, so a device that syncs by the log never hears of it.
    #[test]
    fn an_exclusion_stopped_part_way_leaves_nothing() {
        let u = UserData::open(None).unwrap();
        u.userdata_file().fail_write_at_for_tests(Some(2));
        assert!(u.file().write_blocking(|ud_tx| u.exclude_artist(ud_tx, &AccountId::from_raw("me"), "glass harbour", "Glass Harbour")).is_err(), "its second write was failed");
        u.userdata_file().fail_write_at_for_tests(None);
        assert!(u.excluded_artists(&AccountId::from_raw("me")).unwrap().is_empty(), "no exclusion without its log entry");
    }
}
