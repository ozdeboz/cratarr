//! Beyond (decision 0076, C57): MusicBrainz's albums and artists and Discogs' masters for the words, as search shows them past
//! what Cratarr knows. Its results are a cache, not records (Q33, OQ12 (a)): kept a few minutes per query in memory
//! (`discover::musicbrainz_found`, `discogs::search_masters`), and nothing is made when it answers.
//!
//! - **No name merge.** A MusicBrainz row and a Discogs row are one only where a record holds both the release group and the
//!   master; two albums or two artists of one name from the sources stay two.
//! - **Here by reference, or as the house's.** An album row names the record that holds its release group or its master (`record`),
//!   as merged now, else the record the house has of its artist and title that it is one album with (F11.2, the owner's word: an
//!   outside album never shows beside a record the house has; X8 kept), which an open of it joins; and is had by the one had rule
//!   on that record. An artist row names the artist who holds their MusicBrainz id
//!   (`artist`), had where the library has albums by them. A name alone names no record.
//! - **Had through its names, for display alone (Z6).** A row no record holds is had where the had rule's names clause would hold
//!   it: a live had record of its folded artist and title, holding no reference that contradicts the row's, the name one album's
//!   (Y1). It names no record, and nothing is made or tied.
//! - **Made at open:** an album through `POST /api/records/open` (C56, `labels::open_record`), an artist through
//!   `POST /api/artists/open` (`open_asking`), never by a name, but for the one live artist of the name who holds no MusicBrainz
//!   id (Z2) where the id is MusicBrainz's first sure match for the name, asked at open as the monthly read asks it (T6).
use std::collections::HashMap;

#[cfg(any(test, feature = "test-utils"))]
use super::discogs::FoundMaster;
#[cfg(any(test, feature = "test-utils"))]
use super::discover::{FoundAlbum, FoundArtist};
#[cfg(any(test, feature = "test-utils"))]
use cratarr_store::catalogue::Catalogue;
use cratarr_catalogue::catalogue::identity::Ref;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_domain::ids::served as ids;

/// A MusicBrainz id as MusicBrainz writes it.
pub fn mbid(id: &str) -> String {
    id.trim().to_ascii_lowercase()
}

/// RG5 (X8 across the whole list): what Beyond listed lately, by each album row's reference: how many other rows of its source's list
/// share its artist's name and its title's key, each an album of its own, and when. An open of the row is judged with them
/// (`labels::open_record`, `Catalogue::keep_opened`), as Beyond showed it (`Catalogue::by_reference`). Kept as long as its answers are.
pub type ListedTitles = HashMap<(String, String, String), (usize, i64)>;

/// `f` on what Beyond listed lately (`ListedTitles`): the server's, one for every request; a test's own, as each runs on a thread of
/// its own and many list the same ids at once.
pub fn with_listed<T>(f: impl FnOnce(&mut ListedTitles) -> T) -> T {
    #[cfg(not(any(test, feature = "test-utils")))]
    {
        static LISTED_TITLES: std::sync::OnceLock<std::sync::Mutex<ListedTitles>> = std::sync::OnceLock::new();
        f(&mut LISTED_TITLES.get_or_init(Default::default).lock().unwrap_or_else(|p| p.into_inner()))
    }
    #[cfg(any(test, feature = "test-utils"))]
    {
        thread_local! {
            static LISTED_TITLES: std::cell::RefCell<ListedTitles> = Default::default();
        }
        LISTED_TITLES.with(|kept| f(&mut kept.borrow_mut()))
    }
}

/// How long Beyond's rows are kept for an open of one: as long as its answers are (`discogs::search_masters`' ten minutes).
pub const LISTED_KEEP: i64 = 600;

/// RG5 (X8 across the whole list): the other rows of its source's list Beyond listed lately beside a row of these references
/// (`note_listed`): the most any of them had; none noted, none. Blocking.
pub fn listed_others(refs: &[Ref], now: i64) -> usize {
    with_listed(|kept| {
        refs.iter()
            .filter_map(|r| kept.get(&(r.source.clone(), r.kind.clone(), r.value.to_ascii_lowercase())))
            .filter(|(_, at)| now - *at < LISTED_KEEP)
            .map(|(n, _)| *n)
            .max()
            .unwrap_or(0)
    })
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;
    use cratarr_discography::discography_catalogue::CatalogueReferences;

    pub fn album(group: &str, title: &str, artist: &str) -> FoundAlbum {
        FoundAlbum { release_group: group.into(), title: title.into(), artist: artist.into(), year: Some(2020), kind: Some("Album".into()), cover: format!("/api/covers/release-group/{group}"), have: false }
    }

    pub fn master(id: u64, title: &str, artist: &str) -> FoundMaster {
        FoundMaster { id, title: title.into(), artist: artist.into(), year: Some(2020), cover: None, url: format!("https://www.discogs.com/master/{id}"), track: None }
    }

    pub fn person(id: &str, name: &str) -> FoundArtist {
        FoundArtist { mbid: id.into(), name: name.into(), disambiguation: None, have: false }
    }

    /// A record of this title by Kite Theory holding these references; had with `tracks`.
    pub fn record(cat: &Catalogue, title: &str, tracks: usize, refs: &[(&str, &str, &str)]) -> i64 {
        let record = cat.record_for_tests(title, tracks);
        cat.db_for_tests().execute("UPDATE records SET artist = 'Kite Theory' WHERE id = ?1", [record]).unwrap();
        for (source, kind, value) in refs {
            cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(record), &Ref::new(source, kind, value), "link")).unwrap();
        }
        record
    }

    pub const ARTIST_1: &str = "00000000-0000-4000-8000-000000000581";

    pub const GROUP_1: &str = "00000000-0000-4000-8000-000000000571";

    pub const GROUP_2: &str = "00000000-0000-4000-8000-000000000572";

    pub const GROUP_3: &str = "00000000-0000-4000-8000-000000000573";
}
