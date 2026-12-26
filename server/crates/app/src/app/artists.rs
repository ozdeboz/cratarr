//! Artists' descriptions and photos (the owner, 2026-10-23: Home's Artists to explore, and "slowly build our database
//! with this data"): from TheAudioDB with its public key, as Jellyfin reads it with its own. A builder works through the
//! library's artists at ten a minute while nobody asks for one; one asked for (Home's open artist, not read yet) is read
//! at once. Kept in `artist-info.sqlite`, the photos on disk beside it; read again after a few months, one not found
//! sooner. Personal use: the server reads it for its own listeners and publishes nothing.
//!
//! Where TheAudioDB has no photo, Wikimedia Commons' (0.9.3; the owner, 2026-10-25: "a secondary artist photo source
//! without license hassle"): the artist's Wikidata item as MusicBrainz links it, its image (P18), a 600 px copy of it;
//! freely licensed, so shown with its author and licence (`Credit`). And Discogs' (0.9.5).
//!
//! **On the artist's id (SCENARIOS-DC3 PIC):** an artist here is kept by its id for life (`ar-<n>`), a Listed one (Discover's new
//! artists, no artist here) by its name (`name:<name in lower case>`). Each source's picture is a candidate, kept as it answered
//! (`artist_photos`), and the one picture shown is `cratarr_domain::artist::picture_of`'s: the first to answer that still answers,
//! never replaced by a re-read (`landed`, PIC.4); a source is asked by what the artist holds, never by a name another artist here
//! holds (`photo_asks`, X8, PIC.3); a picture's file is named by its bytes, so another picture is another file and no file a
//! candidate names is ever written over or deleted.

#[cfg(test)]
use cratarr_domain::ids::ArtistId;
#[cfg(test)]
use std::sync::Arc;

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_records::app::artists::ArtistInfo;
    use cratarr_records::app::artists::read_artist;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueReferences};

    /// O9: the builder looks an artist up by the MusicBrainz id its files carry (their reference, `how` "files"), and searches
    /// MusicBrainz by name (`artist?query=`, its most loaded servers) only for an artist without one.
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn an_artist_whose_files_carry_an_mbid_asks_no_search() {
        use cratarr_core::{app::reach::stand_ins::Asked, app::reach::stand_ins::StandIns};
        let _switches = cratarr_store::app::switches::TEST_STATE.read().await;
        let dir = std::env::temp_dir().join(format!("cratarr-o9-artists-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let store = ArtistInfo::open(dir.to_str(), cratarr_records::app::discogs::Discogs::anonymous()).unwrap();
        let serve = Arc::new(crate::app::app_serve::testing::with_empty_catalogue());
        let cat = serve.catalogue();
        let (tagged, bare) = (cat.file().write_blocking(|cat_tx| cat.artist_apart(cat_tx, "Glass Harbour")).unwrap(), cat.file().write_blocking(|cat_tx| cat.artist_apart(cat_tx, "Tide Tables")).unwrap());
        let mbid = "00000000-0000-4000-8000-000000000901";
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::artist(tagged), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", mbid), "files")).unwrap());
        let stand_ins = StandIns::set(Arc::new(|_: &Asked| Some((200, "{}".to_string())))).await;
        let searched = |s: &StandIns| s.asked().iter().filter(|a| a.source == "musicbrainz" && a.path.ends_with("/ws/2/artist") && a.query.contains("query=")).count();
        let (job, records) = (cratarr_core::run::job::Job::for_tests(), crate::app::discography_db::testing::of(&serve));
        read_artist(&store, &serve.library, &serve.catalogue, &records, ArtistId::from_raw(tagged), 1, job).await.unwrap();
        let by_id = searched(&stand_ins);
        read_artist(&store, &serve.library, &serve.catalogue, &records, ArtistId::from_raw(bare), 1, job).await.unwrap();
        let by_name = searched(&stand_ins) - by_id;
        drop(stand_ins);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(by_id, 0, "an artist whose files carry an MBID: looked up by it, no search");
        assert_eq!(by_name, 1, "an artist without one: searched by name, once");
    }
}
