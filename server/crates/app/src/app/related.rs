//! Related artists to explore, on an artist's page (0.9.2; the owner, 2026-10-25: "recommended artists, for example.
//! related artists to explore. That's the best."; "prioritize Bandcamp playable artists"): one ranked row from the
//! artists ListenBrainz finds listened to alongside (its similar artists, by MusicBrainz id) and MusicBrainz's members
//! and collaborators. One the library has opens its own page; a new one its album on Bandcamp, where one plays. Those
//! that play (the library's, and the new ones on Bandcamp) come first. Looked up in the background the first time the
//! page asks, kept 30 days for every account (userdata `related_artists`): MusicBrainz and Bandcamp at one request a
//! second.
#[cfg(any(test, feature = "test-utils"))]
use std::sync::Arc;

#[cfg(any(test, feature = "test-utils"))]
use anyhow::Result;

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;
    use cratarr_records::app::related::Answer;
    use cratarr_records::app::related::Ends;
    use cratarr_records::app::related::Lists;
    use cratarr_records::app::related::MbAnswer;
    use cratarr_records::app::related::begins;
    use cratarr_records::app::related::kept;
    use cratarr_records::app::related::looked;
    use cratarr_records::app::related::marked;
    use cratarr_records::app::related::said_now;

    pub async fn answer(serve: &Arc<cratarr_served::serve::Serve>, outside: &Arc<cratarr_outside::app::outside::Outside>, name: &str, mbid: &str, now: i64, lists: Arc<dyn Lists>) -> Result<Answer> {
        let (s, o, key) = (serve.clone(), outside.clone(), mbid.to_string());
        let (found, due) = cratarr_core::run::spawn_blocking(move || kept(&s.userdata, &o, &key, now)).await??;
        if due {
            start(serve.clone(), outside.clone(), name.to_string(), mbid.to_string(), lists);
        }
        let (looking, reading, no_list) = said_now(outside, mbid, now);
        let artists = marked(&serve.catalogue, found.map(|f| f.artists).unwrap_or_default()).await?;
        Ok(Answer { artists, read: cratarr_records::app::references::ListRead { looking, reading, no_list } })
    }

    /// Looks the artist up in the background through `lists`, unless that runs already (`looked`). The tests' (F8): an artist's open's
    /// job reads it (`read_for`), never a GET (SCENARIOS-LOOKUPS LK.D4 row 15).
    pub fn start(serve: Arc<cratarr_served::serve::Serve>, outside: Arc<cratarr_outside::app::outside::Outside>, name: String, mbid: String, lists: Arc<dyn Lists>) {
        if !begins(&mbid) {
            return;
        }
        cratarr_core::run::job::background(move |job| async move {
            let by = cratarr_outside::app::outside::By::job(&outside, &job);
            let _ends = Ends(mbid.clone());
            if let Err(e) = looked(&serve.catalogue, &serve.userdata, &name, &mbid, lists.as_ref(), by).await {
                tracing::info!("related artists of {name}: {e:#}");
            }
        });
    }

    /// The recommendations' sources in a test: ListenBrainz answering `similar`, MusicBrainz a collaborator, Bandcamp no album; each ask
    /// kept by its source's id.
    pub struct Fake {
        pub asked: std::sync::Mutex<Vec<&'static str>>,
        pub similar: SimilarAnswer,
    }

    /// What a test's ListenBrainz answers to `similar`.
    pub type SimilarAnswer = fn() -> Result<Vec<(String, String, f64)>>;

    impl Lists for Fake {
        fn similar<'a>(&'a self, _: &'a str, _by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, Vec<(String, String, f64)>> {
            self.asked.lock().unwrap().push("listenbrainz");
            let answer = (self.similar)();
            Box::pin(async move { answer })
        }

        fn related<'a>(&'a self, _: &'a str, _by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, MbAnswer> {
            self.asked.lock().unwrap().push("musicbrainz");
            let related = vec![("00000000-0000-4000-8000-000000000812".to_string(), "Salt Meridian".to_string(), "Worked together")];
            Box::pin(async move { Ok(MbAnswer { related, ..MbAnswer::default() }) })
        }

        fn album<'a>(&'a self, _: &'a str, _: &'a str, _by: cratarr_outside::app::outside::By) -> cratarr_core::source::Fut<'a, Option<(String, String)>> {
            self.asked.lock().unwrap().push("bandcamp");
            Box::pin(async { Ok(None) })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::testing::Fake;
    use super::testing::answer;
    use cratarr_records::app::related::Answer;
    use cratarr_records::app::related::Found;
    use cratarr_records::app::related::Lists;
    use cratarr_records::app::related::Related;
    use cratarr_records::app::related::asked;
    use cratarr_records::app::related::kept_or_look;
    use cratarr_records::app::related::marked;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueReferences};
    use cratarr_records::app::records_data::RecordsData;

    /// C55: About, related artists and the photo go by the artist asked for (`asked`): by id, that one, named as the catalogue
    /// names them, with their own MusicBrainz id, though another has the name; by name, the first of it. An id no artist has is
    /// no one's.
    #[test]
    fn about_and_related_go_by_id() {
        let serve = crate::app::app_serve::testing::with_empty_catalogue();
        let cat = serve.catalogue();
        let (first, second) = (cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Rone")).unwrap(), cat.file().write_blocking(|cat_tx| cat.artist_apart(cat_tx, "Rone")).unwrap());
        let (french, other) = ("00000000-0000-4000-8000-000000000301", "00000000-0000-4000-8000-000000000302");
        for (artist, mbid) in [(first, french), (second, other)] {
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::artist(artist), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", mbid), "files")).unwrap());
        }
        let id = cratarr_domain::ids::served::artist;
        let by = |asked_id: Option<&str>, name: &str| asked(&serve.library, &serve.catalogue, asked_id, name).unwrap().map(|a| (a.id, a.name, a.mbid));
        assert_eq!(by(Some(id(second).as_str()), ""), Some((id(second), "Rone".to_string(), Some(other.to_string()))), "by id: that one");
        assert_eq!(by(None, "RONE"), Some((id(first), "RONE".to_string(), Some(french.to_string()))), "a bare name: the first");
        assert_eq!(by(Some("ar-999999"), "Rone"), None, "an id no artist has");
    }

    // ---- A1.2: related artists marked by their MusicBrainz id

    /// A serve with a catalogue, and a library artist of `name` (a had record, credited first), holding MusicBrainz id `mbid` where given.
    fn library_artist(serve: &cratarr_served::serve::Serve, name: &str, mbid: Option<&str>) -> i64 {
        let cat = serve.catalogue();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_apart(cat_tx, name)).unwrap();
        let record = cat.record_for_tests(&format!("{name}'s album"), 2);
        cat.db_for_tests().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'files')", rusqlite::params![record, artist]).unwrap();
        if let Some(m) = mbid {
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::artist(artist), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", m), "files")).unwrap());
        }
        artist
    }

    fn serve_with_catalogue() -> Arc<cratarr_served::serve::Serve> {
        crate::app::app_serve::testing::with_empty_catalogue()
    }

    fn related(name: &str, mbid: &str) -> Related {
        Related { name: name.into(), mbid: Some(mbid.into()), why: vec!["Listened alongside".into()], id: None, number: None, picture: None, bandcamp: None, album: None, score: 0.5 }
    }

    /// A1.2.1: a related "Mo’ Horizons" carries MusicBrainz id A7, which the library's "mo'horizons" holds: marked theirs (`id`), so
    /// not new, and Discover's "Like <seed>" skips it.
    #[tokio::test]
    async fn a_related_artist_is_the_library_artist_who_holds_their_id() {
        const A7: &str = "00000000-0000-4000-8000-000000000c07";
        let serve = serve_with_catalogue();
        let horizons = library_artist(&serve, "mo'horizons", Some(A7));
        let marks = marked(&serve.catalogue, vec![related("Mo\u{2019} Horizons", A7)]).await.unwrap();
        assert_eq!(marks[0].id.as_deref(), Some(cratarr_domain::ids::served::artist(horizons).as_str()), "theirs by the id");
    }

    /// A1.2.2: a related "Glass Harbour" with id A8 is the library's by name only where it can be no other: (a) one library "Glass
    /// Harbour" holding no MusicBrainz id: marked; (b) one holding another id: new; (c) two of the name: new.
    #[tokio::test]
    async fn a_related_artist_by_name_only_where_one_with_no_id_has_it() {
        const A8: &str = "00000000-0000-4000-8000-000000000c08";
        let serve = serve_with_catalogue();
        let one = library_artist(&serve, "Glass Harbour", None);
        assert_eq!(marked(&serve.catalogue, vec![related("Glass Harbour", A8)]).await.unwrap()[0].id.as_deref(), Some(cratarr_domain::ids::served::artist(one).as_str()), "(a)");
        let serve = serve_with_catalogue();
        library_artist(&serve, "Glass Harbour", Some("00000000-0000-4000-8000-000000000c09"));
        assert_eq!(marked(&serve.catalogue, vec![related("Glass Harbour", A8)]).await.unwrap()[0].id, None, "(b) a namesake holding another id: new");
        let serve = serve_with_catalogue();
        library_artist(&serve, "Glass Harbour", None);
        library_artist(&serve, "Glass Harbour", None);
        assert_eq!(marked(&serve.catalogue, vec![related("Glass Harbour", A8)]).await.unwrap()[0].id, None, "(c) two of the name: new");
    }

    /// A1.2.3: a look kept a month carries no marks of its own: each answer marks again, so an artist the library gained since is marked
    /// at once, and one kept marked who is no longer the library's is not.
    #[tokio::test]
    async fn a_kept_look_is_marked_as_the_library_is_now() {
        const SEED: &str = "00000000-0000-4000-8000-000000000c10";
        const A9: &str = "00000000-0000-4000-8000-000000000c11";
        let serve = serve_with_catalogue();
        let stale = Related { id: Some("ar-999999".into()), ..related("Paper Lantern", "00000000-0000-4000-8000-000000000c12") };
        let found = Found { at: cratarr_core::app::moment::now_secs(), artists: vec![related("Tape Club", A9), stale], unasked: false };
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_related_artists(ud_tx, SEED, found.at, &serde_json::to_string(&found).unwrap())).unwrap();
        let club = library_artist(&serve, "Tape Club", Some(A9));
        let lists: Arc<dyn Lists> = Arc::new(Fake { asked: Default::default(), similar: || Ok(Vec::new()) });
        let answered = answer(&serve, &serve.outside, "Seed", SEED, cratarr_core::app::moment::now_secs(), lists).await.unwrap();
        let ids: Vec<Option<String>> = answered.artists.iter().map(|a| a.id.clone()).collect();
        assert_eq!(ids, [Some(cratarr_domain::ids::served::artist(club)), None], "marked as the library is now");
        let discover = kept_or_look(&serve.catalogue, &serve.userdata, "Seed", SEED, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
        assert_eq!(discover.artists[0].id, Some(cratarr_domain::ids::served::artist(club)), "Discover's look too");
    }

    /// BC-1: read with nobody there (Discover's look by night), a new artist's album on Bandcamp is not asked for, and what is kept is
    /// due at once for someone, whose read asks for it. The night leaves it its month.
    #[tokio::test]
    async fn related_artists_read_by_night_wait_for_someone_for_bandcamp() {
        use cratarr_core::run::job::Job;
        use cratarr_outside::app::outside::{By, Outside};
        use cratarr_records::app::related::{kept, looked};
        const SEED: &str = "00000000-0000-4000-8000-000000000c20";
        let _state = cratarr_records::app::references::TestState::set().await;
        let serve = serve_with_catalogue();
        let nothing = cratarr_outside::app::fake::Fake::new(Arc::new(|_| Some((404, String::new()))));
        let outside = Outside::faked(nothing.clone());
        let lists = fake(|| Ok(vec![("00000000-0000-4000-8000-000000000c21".into(), "Paper Lantern".into(), 9.0)]));
        let look = async |by: By| {
            lists.asked.lock().unwrap().clear();
            looked(&serve.catalogue, &serve.userdata, "Seed", SEED, lists.as_ref(), by).await.unwrap();
            lists.asked.lock().unwrap().contains(&"bandcamp")
        };
        let due = || kept(&serve.userdata, &outside, SEED, cratarr_core::app::moment::now_secs()).unwrap().1;
        let night = By::background(&outside, &Job::for_tests());
        assert_eq!((look(night.clone()).await, due()), (false, true), "by night: Bandcamp not asked, due for someone");
        let found = kept_or_look(&serve.catalogue, &serve.userdata, "Seed", SEED, night).await.unwrap();
        assert_eq!((found.artists.len(), nothing.asked().len()), (2, 0), "the next night reads what is kept");
        assert_eq!((look(By::job(&outside, &Job::for_tests())).await, due()), (true, false), "for someone: asked, and not due again");
    }

    // ---- F8 (preview 1's fix batch): the recommendations say what they read, and what they could not

    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn fake(similar: fn() -> Result<Vec<(String, String, f64)>>) -> Arc<Fake> {
        Arc::new(Fake { asked: Default::default(), similar })
    }

    /// The recommendations asked at `now` once no look runs: each look's end waited for (`LOOK_ENDED`), not a count of short
    /// sleeps that a busy machine outlasts (TS01, `app::related`'s timing); a test fails rather than waits for good.
    async fn ended(serve: &Arc<cratarr_served::serve::Serve>, name: &str, mbid: &str, now: i64, lists: &Arc<Fake>) -> Answer {
        loop {
            // Listening before asking, so a look that ends meanwhile is heard.
            let ending = cratarr_records::app::related::LOOK_ENDED.notified();
            tokio::pin!(ending);
            ending.as_mut().enable();
            let a = answer(serve, &serve.outside, name, mbid, now, lists.clone()).await.unwrap();
            if !a.read.looking {
                return a;
            }
            tokio::time::timeout(std::time::Duration::from_secs(30), ending).await.expect("still looking");
        }
    }

    /// F8.1 (c), as corrected (the recommendations read ListenBrainz and MusicBrainz, never Last.fm): while a look runs
    /// they say so, naming the source it asks first; MusicBrainz switched off, a look asks it nothing (nor for the new artists' albums on
    /// Bandcamp, which MusicBrainz links), still reads ListenBrainz, and they say MusicBrainz is switched off, in F1's words; switched on
    /// again, a look at once that asks it. A look that heard no source (ListenBrainz's connection reset, MusicBrainz off) keeps nothing
    /// and names both; a later open within the retry time asks nothing, one after it asks again.
    #[tokio::test]
    async fn the_recommendations_say_what_they_read_and_what_is_off() {
        use cratarr_store::{app::switches::MUSICBRAINZ, app::switches::set_for_tests};
        let state = cratarr_records::app::references::TestState::set().await;
        set_for_tests(state.held(), MUSICBRAINZ, false);
        let serve = crate::app::app_serve::testing::with_empty_catalogue();
        let (mbid, t) = ("00000000-0000-4000-8000-000000000810", cratarr_core::app::moment::now_secs());
        let lists = fake(|| Ok(vec![("00000000-0000-4000-8000-000000000811".into(), "Glass Harbour".into(), 0.9)]));
        let first = answer(&serve, &serve.outside, "Kite Theory", mbid, t, lists.clone()).await.unwrap();
        assert_eq!((first.read.looking, first.read.reading, first.read.no_list.clone()), (true, Some("listenbrainz"), None), "a look runs, asking ListenBrainz first");
        let off = ended(&serve, "Kite Theory", mbid, t, &lists).await;
        assert_eq!(off.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Glass Harbour"], "ListenBrainz still read");
        let shown = serde_json::to_value(&off).unwrap();
        assert_eq!(shown["no_list"], serde_json::json!([{ "source": "musicbrainz", "said": "off" }]), "{shown}");
        assert!(shown.get("reading").is_none() && shown["looking"] == false, "{shown}");
        assert_eq!(*lists.asked.lock().unwrap(), ["listenbrainz"], "MusicBrainz asked nothing, nor Bandcamp through its links");
        assert!(!answer(&serve, &serve.outside, "Kite Theory", mbid, t + 60, lists.clone()).await.unwrap().read.looking, "not looked again while it stays off");
        // Switched on again: a look at once, MusicBrainz asked.
        set_for_tests(state.held(), MUSICBRAINZ, true);
        assert!(answer(&serve, &serve.outside, "Kite Theory", mbid, t + 60, lists.clone()).await.unwrap().read.looking, "read at once");
        let on = ended(&serve, "Kite Theory", mbid, t + 60, &lists).await;
        assert_eq!(on.read.no_list, None, "every source answered");
        let mut names: Vec<&str> = on.artists.iter().map(|a| a.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["Glass Harbour", "Salt Meridian"]);
        assert_eq!(*lists.asked.lock().unwrap(), ["listenbrainz", "listenbrainz", "musicbrainz", "bandcamp", "bandcamp"]);
        // A look that heard no source: nothing kept, both named; asked again only after the retry time.
        set_for_tests(state.held(), MUSICBRAINZ, false);
        let unheard = "00000000-0000-4000-8000-000000000813";
        let reset = fake(|| Err(anyhow::anyhow!("error sending request: Connection reset by peer (os error 104)")));
        assert!(answer(&serve, &serve.outside, "Paper Lantern", unheard, t, reset.clone()).await.unwrap().read.looking);
        let none = ended(&serve, "Paper Lantern", unheard, t, &reset).await;
        assert!(none.artists.is_empty());
        assert_eq!(
            serde_json::to_value(&none).unwrap()["no_list"],
            serde_json::json!([{ "source": "listenbrainz", "said": "unanswered" }, { "source": "musicbrainz", "said": "off" }])
        );
        assert!(serve.userdata.related_artists(unheard).unwrap().is_none(), "nothing kept");
        assert!(!answer(&serve, &serve.outside, "Paper Lantern", unheard, t + 60, reset.clone()).await.unwrap().read.looking, "not asked again within the retry time");
        let retry = cratarr_records::app::discover::LIST_RETRY_SECS;
        assert!(answer(&serve, &serve.outside, "Paper Lantern", unheard, t + retry + 60, reset.clone()).await.unwrap().read.looking, "a later open asks again");
        ended(&serve, "Paper Lantern", unheard, t + 60, &reset).await;
        assert_eq!(*reset.asked.lock().unwrap(), ["listenbrainz", "listenbrainz"]);
    }
}
