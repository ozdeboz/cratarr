//! RT01 (the owner's decision, "Retention of records not had"): records not had (from discographies, lists and requests, with
//! no tracks) pile up three to one against records had. One that no list showed and nobody opened for six months is forgotten,
//! with its references and credits; a tombstone keeps its id, so an old link answers "no longer known", and no id is given
//! again. In the same daily pass (RT01b), the kept lists of a record not had go after thirty days unopened, read again when
//! asked for, and an artist left with nothing is forgotten as a record is. Before them (RT01c, F3), the library's artists'
//! MusicBrainz and Discogs lists are read again, a month's thirtieth a day, so what is read counts as seen. After them (C56), the
//! labels' rows read thirty days ago go: a cache, not records (Q33).
//!
//! - **Never while something points at it.** The catalogue keeps what it holds itself (`Catalogue::forget_quiet`: a choice or
//!   a reference by hand, a confirmation, a merge, an expected folder, a retired record, a link from before 0.16, a request's
//!   shared name); this gathers the rest: every request's record, whatever its status, every record on Soulseek's list, and
//!   what the user data and the stores in the data folder name, as for an artist (`protected`, Z5). An artist is kept by a
//!   record's credit, a reference by hand or confirmed, an id from before 0.16 (`Catalogue::forget_quiet_artists`), and by a
//!   track's credit, anything the user data names them in (a favourite, plays, a rating, words) and the stores in the data
//!   folder (every account's crates, their seeds and conditions; the queues): `protected_artists`. A track's credit counts its
//!   files out of the library's sight too, in a trash or a parked library (RF16, `credited_aside`): an Undo, or the library brought
//!   back, finds its guests as themselves.
//! - **Artists wait for the library** (W2): a track's credit is held in Cratarr's own library alone, so no artist is forgotten
//!   until it has been built whole at its layout, and while it credits nobody though the catalogue holds live tracks
//!   (`credits_kept`). One of another layout, or library.sqlite deleted as a repair, holds no credit until its first build ends;
//!   a restart with it built waits for nothing. Records not had and kept lists go as ever.
//! - **Seen** is a list read: each sees what it lists (`Catalogue::keep_listing`), Bandcamp's too (Z4, the owner's rule: an
//!   artist page's reads refresh what they show), and MusicBrainz's or Discogs' the artist's records only Bandcamp knows
//!   (`Catalogue::bandcamp_only_seen`), as Bandcamp's lists only its search box's first answers (O4). A page showing a record sees
//!   nothing; opening it does (C54). The paced re-read (`reread`) comes to each library artist once a month, never to Bandcamp's
//!   list: a library artist neither MusicBrainz nor Discogs knows has their records only Bandcamp knows seen instead (Z4); a list
//!   it cannot read (an outage, a switch, a pause) keeps that artist's records not had seen instead.
//! - **Once a day:** looked at hourly, run where the catalogue's note says the last pass is a day old or more (`pass`), so a
//!   restart does not run it again.
//! - **After a long gap** (Z9: an outage, a clock that jumped forward): a pass more than three days after the last re-reads as
//!   ever, but forgets no record until a whole month of re-reads has passed (`forgetting_waits`), as what the re-read has not
//!   come to again would look unseen.
//! - **A clock that ran ahead and was put right** (U9): a pass or a wait noted more than a day ahead of now is no reason to wait for
//!   it. The pass runs, and the forgetting waits a month from now at most.
#[cfg(any(test, feature = "test-utils"))]
use cratarr_store::catalogue::Catalogue;

/// Test helpers, for this module's tests and those moved up to the crates above (SPLIT-PLAN 3.2).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;
    use cratarr_domain::ids::served as ids;
    use cratarr_discography::discography_catalogue::CatalogueReferences;
    use cratarr_catalogue::catalogue_ext::CatalogueTracks;

    /// RT01's clock in the tests: now, and a month.
    pub const NOW: i64 = 1_800_000_000;

    /// A data folder of the test's own, empty.
    pub fn data_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("cratarr-retention-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    pub fn references(cat: &Catalogue, artist: i64) -> usize {
        cat.references_of(&ids::artist(artist)).unwrap().len()
    }

    /// Tide Tables by Glass Harbour, one file in catalogue folder `folder`: an album the library credits beside the guest's.
    pub fn tide_tables(cat: &Catalogue, folder: i64) {
        let rel = "Glass Harbour/Tide Tables (2012)/01 Ebb.flac";
        cat.execute_for_tests(&format!(
            "INSERT INTO files (folder, rel, size, mtime, state, format, bitrate, duration_ms, came) VALUES ({folder}, '{rel}', 25000000, 1760000000, 1, 'FLAC', 900, 220000, 1760000000)"
        ));
        cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(folder), rel, &[("title", "Ebb"), ("artist", "Glass Harbour"), ("tracknumber", "1"), ("album", "Tide Tables"), ("albumartist", "Glass Harbour")]);
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
    }

    /// The MusicBrainz id Ferro Lane holds by his files (RF16): one forgetting him would delete.
    pub const FERRO_ID: &str = "00000000-0000-4000-8000-000000000951";
}
