//! The tests moved with the methods of `records_data`.

#[cfg(test)]
mod tests {
    use super::super::*;
    use cratarr_discography::discography_data::UserDataOverrides;
    use crate::app::records_data::RecordsData;

    #[test]
    fn a_mark_is_set_and_taken_away_and_moves_its_stamp() {
        let u = UserData::open(None).unwrap();
        let before = u.marks_stamp().unwrap();
        u.file().write_blocking(|ud_tx| u.set_classical_mark(ud_tx, "al-1", Some(cratarr_domain::record::ClassicalMark::Not), 5)).unwrap();
        assert_eq!(u.classical_mark("al-1").unwrap(), Some(cratarr_domain::record::ClassicalMark::Not));
        assert_ne!(u.marks_stamp().unwrap(), before);
        u.file().write_blocking(|ud_tx| u.set_classical_mark(ud_tx, "al-1", None, 6)).unwrap();
        assert!(u.classical_marks().unwrap().is_empty());
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod overrides_testing {
    use anyhow::Result;
    use rusqlite::Connection;

    /// `move_classical_marks`: the classical marks moved in as `classical`.
    pub fn move_classical_marks(conn: &Connection) -> Result<()> {
        cratarr_store::userdata::overrides::move_classical_marks(conn)
    }
}

#[cfg(test)]
mod overrides_tests {
    use cratarr_store::userdata::UserData;
    use crate::app::records_data::testing::move_classical_marks;
    use cratarr_discography::discography_data::UserDataOverrides;
    use crate::app::records_data::RecordsData;

    #[test]
    fn the_classical_marks_move_in_as_classical() {
        let u = UserData::open(None).unwrap();
        u.db()
            .execute_batch("INSERT INTO classical_marks (album, mark, at) VALUES ('al-1', 'classical', 5), ('al-2', 'not', 6);")
            .unwrap();
        move_classical_marks(&u.db()).unwrap();
        move_classical_marks(&u.db()).unwrap();
        let all = u.overrides().unwrap();
        assert_eq!((all["al-1"].classical, all["al-2"].classical), (Some(true), Some(false)));
        assert_eq!(u.classical_marks().unwrap().len(), 2, "read as marks still");
    }
}
