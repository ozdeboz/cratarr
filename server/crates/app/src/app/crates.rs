//! Crates (decision 0024): the built-in ones and one's own, Sounds like, the fits and the taste that rank them, Home's
//! crates and what is excluded everywhere (decisions 0083, 0094). Worked out over the playlist service, which keeps their
//! stores, the journal and its Undo, the favourites heard and the rows (SP3-U: split from it; the crates use the
//! playlists, never the reverse).

#[cfg(test)]
use cratarr_domain::ids::{AccountId, CrateId};
#[cfg(any(test, feature = "test-utils"))]
use std::sync::Arc;

#[cfg(test)]
use cratarr_core::app::error::ToggleError;
#[cfg(test)]
use std::collections::HashSet;
#[cfg(any(test, feature = "test-utils"))]
use std::collections::HashMap;


/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;
    use std::path::PathBuf;
    use cratarr_crates::app::crates::CrateService;

    /// The one similarity's library over these files (`shared_alike`), for the tests here and the crates' above.
    pub fn shared_alike(files: &Arc<Vec<cratarr_rules::crates::Facts>>, core: Option<&Arc<cratarr_rules::crates::AlikeCore>>, membership: &HashMap<String, Vec<String>>) -> Arc<cratarr_rules::crates::Alike> {
        cratarr_crates::app::crates::shared_alike(files, core, membership)
    }

    /// The layers over a core gone let go (`let_go_of_gone_layers`), for the tests here and the crates' above.
    pub fn let_go_of_gone_layers() {
        cratarr_crates::app::crates::let_go_of_gone_layers();
    }

    /// The kept layer of these playlists over `core` (`LAYERS`'s `Layers::of`), for the tests here and the crates' above: the
    /// layers stay the module's own, so a test reaches them through this.
    pub fn layers_of(core: &Arc<cratarr_rules::crates::AlikeCore>, files: &[cratarr_rules::crates::Facts], membership: &HashMap<String, Vec<String>>) -> Arc<cratarr_rules::crates::AlikeLayer> {
        cratarr_crates::app::crates::LAYERS.lock().unwrap_or_else(|p| p.into_inner()).of(core, files, membership)
    }

    /// Accounts' layers of a test's own, none kept yet (`Layers`): its `of` keeps and makes them as the shared ones do.
    pub struct Layers(cratarr_crates::app::crates::Layers);

    impl Default for Layers {
        fn default() -> Self {
            Self::new()
        }
    }

    impl Layers {
        /// None kept yet.
        pub fn new() -> Self {
            Self(cratarr_crates::app::crates::Layers(Vec::new()))
        }

        /// The layer of these playlists over `core`, kept or made (`Layers::of`).
        pub fn of(&mut self, core: &Arc<cratarr_rules::crates::AlikeCore>, files: &[cratarr_rules::crates::Facts], membership: &HashMap<String, Vec<String>>) -> Arc<cratarr_rules::crates::AlikeLayer> {
            self.0.of(core, files, membership)
        }
    }

    /// The playlists' tests' service (`playlists::testing`), with the crates over it.
    pub async fn service() -> (PathBuf, CrateService) {
        service_with(None).await
    }

    /// `service`, with Cratarr's own library as `main` hands it.
    pub async fn service_with(served: Option<Arc<cratarr_served::serve::Serve>>) -> (PathBuf, CrateService) {
        let (d, playlists) = crate::app::playlists::testing::service_with(served).await;
        (d, CrateService::new(Arc::new(playlists)))
    }
}

#[cfg(test)]
mod undo_tests {
    use super::*;
    use crate::app::playlists::testing::{refused, reverse_kept};
    use cratarr_store::journal::Journal;
    use cratarr_crates::app::crates::testing::crates_reverse_kept;
    use super::testing::{service, service_with};
    use cratarr_crates::app::crates::CrateLook;
    use cratarr_crates::app::crates::NotArtist;
    use cratarr_crates::app::crates::out;
    use cratarr_discography::discography_catalogue::CatalogueArtists;
    use cratarr_listening::app::listening_data::UserDataLeftOut;
    use cratarr_crates::app::crates_data::CratesData;

    #[tokio::test]
    async fn a_bandcamp_preview_goes_in_no_playlist_and_seeds_no_crate() {
        let (d, s) = service().await;
        s.create("Chill", &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let preview = cratarr_outside::bandcamp::track_id("https://a.bandcamp.com/album/b", 1);
        let added = s.append_tracks("Chill", cratarr_outside::bandcamp_ids::SOURCE, std::slice::from_ref(&preview), false, &cratarr_domain::serve::who::Acting::Cratarr).await;
        assert!(matches!(added, Err(ToggleError::Refused(m)) if m == cratarr_outside::bandcamp_ids::NOT_KEPT));
        assert!(s.entries("Chill", &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().is_empty());
        let like = cratarr_rules::crates::like_crate("like", "Like it", vec![preview], cratarr_rules::crates::LIKE_COUNT).conditions;
        assert!(matches!(s.crate_save(None, "Like it", like, &cratarr_domain::serve::who::Acting::Cratarr).await, Err(ToggleError::Refused(m)) if m == cratarr_outside::bandcamp_ids::NOT_KEPT));
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn crates_and_spoken_names_are_put_back() {
        let (d, s) = service().await;
        let cond = |v: &str| cratarr_rules::crates::Condition::new("genre", false, cratarr_rules::crates::Value::AnyOf { values: vec![v.into()] });
        let (id, made) = s.crate_save(None, "Jazz", vec![cond("Jazz")], &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let (_, changed) = s.crate_save(Some(&cratarr_domain::ids::CrateId::from_raw(id.as_str())), "Jazzy", vec![cond("Bebop")], &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        crates_reverse_kept(&s, &changed.unwrap(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(s.crate_def(&cratarr_domain::ids::CrateId::from_raw(id.as_str()), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().name, "Jazz");
        let gone = s.crate_delete(&cratarr_domain::ids::CrateId::from_raw(id.as_str()), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().unwrap();
        assert!(s.crate_def(&cratarr_domain::ids::CrateId::from_raw(id.as_str()), &cratarr_domain::serve::who::Acting::Cratarr).await.is_err());
        crates_reverse_kept(&s, &gone, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(s.crate_def(&cratarr_domain::ids::CrateId::from_raw(id.as_str()), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().conditions, vec![cond("Jazz")], "back with its own id");
        s.crate_save(Some(&cratarr_domain::ids::CrateId::from_raw(id.as_str())), "Jazz", vec![cond("Swing")], &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(refused(crates_reverse_kept(&s, &made.unwrap(), &cratarr_domain::serve::who::Acting::Cratarr).await), "It changed since; nothing was undone.");

        s.create("Chill", &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let said = s.set_spoken("Chill", &["calm".into()], &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().unwrap();
        assert_eq!(s.set_spoken("Chill", &["calm".into()], &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap(), None, "no change, no token");
        reverse_kept(&s, &said, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(s.sync().spoken().remove("Chill").unwrap_or_default().is_empty());
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn all_of_where_a_track_has_one_value_is_refused_saved_previewed_or_drawn() {
        // 0.13, decision 0088: refused as unanswerable (422), naming the axis; on the axes of several values, kept.
        let (d, s) = service().await;
        let years = vec![cratarr_rules::crates::Condition::new("year", false, cratarr_rules::crates::Value::AllOf { values: vec!["1994".into(), "2005".into()] })];
        let said = |e: Option<ToggleError>| match e {
            Some(ToggleError::Unanswerable(m)) => m,
            other => panic!("not refused as unanswerable: {other:?}"),
        };
        assert!(said(s.crate_save(None, "Years", years.clone(), &cratarr_domain::serve::who::Acting::Cratarr).await.err()).contains("Year"));
        assert!(said(s.crate_page(&years, None, 0, 50, &CrateLook::default(), &cratarr_domain::serve::who::Acting::Cratarr).await.err()).contains("Year"));
        assert!(said(s.crate_lines_in_order(&years, None, &CrateLook::default(), &cratarr_domain::serve::who::Acting::Cratarr).await.err()).contains("Year"), "what Play plays");
        assert!(said(s.crate_profile(&years, None, &[], &[], &cratarr_domain::serve::who::Acting::Cratarr).await.err()).contains("Year"), "its profile, asked while it is made");
        let curve = s.like_curve(&["tr-1".to_string()], &[], cratarr_rules::crates::LikeMode::Either, None, &[], false, None, false, &years, &cratarr_domain::serve::who::Acting::Cratarr).await;
        assert!(said(curve.err()).contains("Year"));
        let jazz_funk = vec![cratarr_rules::crates::Condition::new("genre", false, cratarr_rules::crates::Value::AllOf { values: vec!["Jazz".into(), "Funk".into()] })];
        let (id, _) = s.crate_save(None, "Jazz-funk", jazz_funk.clone(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(s.crate_def(&cratarr_domain::ids::CrateId::from_raw(id.as_str()), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().conditions, jazz_funk);
        assert!(s.condition_names(&jazz_funk).await.unwrap().is_empty(), "no library ids, no names");
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn not_in_this_crate_goes_in_ones_own_crates_filter_once_and_is_taken_back() {
        // Decision 0083: one's own crate's "Artist is not", as set by hand; its undo the crate's.
        let (d, s) = service().await;
        let cond = |v: &str| cratarr_rules::crates::Condition::new("genre", false, cratarr_rules::crates::Value::AnyOf { values: vec![v.into()] });
        let not_air = cratarr_rules::crates::Condition::new("artist", true, cratarr_rules::crates::Value::AnyOf { values: vec!["Air".into()] });
        let (id, _) = s.crate_save(None, "Jazz", vec![cond("Jazz")], &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let (other, _) = s.crate_save(None, "Bebop", vec![cond("Bebop")], &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let (listed, undo) = s.crate_not_artist(&cratarr_domain::ids::CrateId::from_raw(id.as_str()), "Air", &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(listed, [NotArtist { key: "air".into(), name: "Air".into() }]);
        let (_, again) = s.crate_not_artist(&cratarr_domain::ids::CrateId::from_raw(id.as_str()), "AIR", &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(undo.is_some() && again.is_none(), "once");
        assert_eq!(s.crate_def(&cratarr_domain::ids::CrateId::from_raw(id.as_str()), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().conditions, vec![cond("Jazz"), not_air.clone()]);
        assert_eq!(s.crate_def(&cratarr_domain::ids::CrateId::from_raw(other.as_str()), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().conditions, vec![cond("Bebop")], "that crate only");
        let (left, back) = s.crate_not_artist_back(&cratarr_domain::ids::CrateId::from_raw(id.as_str()), "air", &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(left.is_empty());
        assert_eq!(s.crate_def(&cratarr_domain::ids::CrateId::from_raw(id.as_str()), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().conditions, vec![cond("Jazz")], "taken back");
        assert_eq!(s.crate_not_artist_back(&cratarr_domain::ids::CrateId::from_raw(id.as_str()), "air", &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().1, None, "nothing left to take back");
        crates_reverse_kept(&s, &back.unwrap(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(s.crate_def(&cratarr_domain::ids::CrateId::from_raw(id.as_str()), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().conditions, vec![cond("Jazz"), not_air], "the take-back undone");
        assert!(matches!(s.crate_not_artist(&cratarr_domain::ids::CrateId::from_raw(id.as_str()), "  ", &cratarr_domain::serve::who::Acting::Cratarr).await, Err(ToggleError::Refused(_))));
        // A crate not there is gone, in a crate's words (DC1b.5, T-DC1b-7).
        assert!(matches!(s.crate_not_artist(&cratarr_domain::ids::CrateId::from_raw("c-none"), "Air", &cratarr_domain::serve::who::Acting::Cratarr).await, Err(ToggleError::NotFound(w)) if w == "That crate is gone."));
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn a_fixed_crate_keeps_the_artists_left_out_of_it_beside_it() {
        // Decision 0083: a fixed crate has no filter of one's own; what is added is kept by its id, applied with its
        // own conditions.
        let (d, s) = service().await;
        let not_air = cratarr_rules::crates::Condition::new("artist", true, cratarr_rules::crates::Value::AnyOf { values: vec!["Air".into()] });
        let (listed, undo) = s.crate_not_artist(&cratarr_domain::ids::CrateId::from_raw("genre:Jazz"), "Air", &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(listed, [NotArtist { key: "air".into(), name: "Air".into() }]);
        assert_eq!(s.crate_def(&cratarr_domain::ids::CrateId::from_raw("genre:Jazz"), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().conditions[1..], [not_air]);
        assert_eq!(s.crate_def(&cratarr_domain::ids::CrateId::from_raw("genre:Rock"), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().conditions.len(), 1, "that crate only");
        assert_eq!(s.crate_not_artist(&cratarr_domain::ids::CrateId::from_raw("genre:Jazz"), "air", &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().1, None, "once");
        assert_eq!(s.crate_not_artists(&cratarr_domain::ids::CrateId::from_raw("genre:Jazz"), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().len(), 1);
        // The permanent Unlisted, as the Crates page lists it.
        s.crate_not_artist(&cratarr_domain::ids::CrateId::from_raw("unlisted"), "Bonobo", &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(s.permanent_crates(&cratarr_domain::serve::who::Acting::Cratarr).await.unwrap()[0].conditions.len(), 2);
        let (left, _) = s.crate_not_artist_back(&cratarr_domain::ids::CrateId::from_raw("unlisted"), "bonobo", &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(left.is_empty() && s.permanent_crates(&cratarr_domain::serve::who::Acting::Cratarr).await.unwrap()[0].conditions.len() == 1, "taken back");
        crates_reverse_kept(&s, &undo.unwrap(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(s.crate_not_artists(&cratarr_domain::ids::CrateId::from_raw("genre:Jazz"), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().is_empty(), "undone");
        assert_eq!(s.crate_def(&cratarr_domain::ids::CrateId::from_raw("genre:Jazz"), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().conditions.len(), 1);
        std::fs::remove_dir_all(&d).ok();
    }

    /// `data` section 9: a Sounds like kept as a link goes to the crate of what its seed became, its count kept. Anything else is
    /// what it says it is.
    #[tokio::test]
    async fn an_old_sounds_like_is_the_crate_of_what_its_seed_became() {
        let (d, s) = service().await;
        { let cat = s.lib().catalogue(); cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Björk")) }.unwrap();
        { let cat = s.lib().catalogue(); cat.file().write_blocking(|cat_tx| cat.note_artists_moved(cat_tx)) }.unwrap();
        let old = "ar-5vcUvYmuWJAgyxLXEUmaPz";
        assert_eq!(s.like_now(&cratarr_domain::ids::CrateId::from_raw(format!("like:{old}@50"))).await.as_ref().map(CrateId::as_str), Some("like:ar-1@50"));
        assert_eq!(s.like_now(&cratarr_domain::ids::CrateId::from_raw(format!("like:{old}"))).await.as_ref().map(CrateId::as_str), Some("like:ar-1"));
        for stands in ["like:ar-1", "like:al-5vcUvYmuWJAgyxLXEUmaPz", "like:list:Chill", "genre:Dub", "c-mine"] {
            assert_eq!(s.like_now(&cratarr_domain::ids::CrateId::from_raw(stands)).await, None, "{stands}");
        }
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn an_artist_is_excluded_everywhere_once_per_account_and_taken_back() {
        let served = cratarr_served::serve::Serve::open(None, &|_| None).unwrap();
        served.accounts.users.set("me", "pw").unwrap();
        served.accounts.sessions.set_required(false).unwrap();
        let (d, s) = service_with(Some(served.clone())).await;
        // As a request while signing in is off: the owner's account (A3: Cratarr's own work is no one's).
        let me = cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("me"), admin: true, scope: cratarr_domain::serve::who::Scope::Full, home: true };
        let (a, undo) = s.exclude_artist("The Avalanches", &me).await.unwrap();
        assert_eq!((a.key.as_str(), a.name.as_str()), ("avalanches", "The Avalanches"));
        assert!(undo.is_some());
        assert_eq!(s.exclude_artist("the avalanches", &me).await.unwrap().1, None, "once, by their key");
        assert_eq!(s.artists_out(&me).await.unwrap(), HashSet::from(["avalanches".to_string()]), "what every pick reads");
        assert_eq!(s.excluded_songs_of(Some("me")).await.unwrap(), HashSet::new(), "no file credits them here");
        assert!(served.userdata.excluded_artists(&AccountId::from_raw("you")).unwrap().is_empty(), "each account its own");
        let (key, back) = s.include_artist("avalanches", &me).await.unwrap();
        assert!(key == "avalanches" && s.excluded_artist_list(&me).await.unwrap().is_empty(), "taken back");
        assert_eq!(s.include_artist("avalanches", &me).await.unwrap().1, None, "not on it any more");
        crates_reverse_kept(&s, &back.unwrap(), &me).await.unwrap();
        assert_eq!(s.excluded_artist_list(&me).await.unwrap().len(), 1, "the take-back undone");
        assert!(matches!(s.exclude_artist(" ", &me).await, Err(ToggleError::Refused(_))));
        let (d2, none) = service().await;
        assert!(matches!(none.exclude_artist("Air", &cratarr_domain::serve::who::Acting::Cratarr).await, Err(ToggleError::Refused(_))), "Cratarr's own library is needed");
        assert!(none.artists_out(&cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().is_empty());
        for d in [d, d2] {
            std::fs::remove_dir_all(&d).ok();
        }
    }

    /// S11: an artist put out everywhere and their view's change (LVA.1) are one write, so a failure at the second leaves
    /// neither: the answer's error is the whole story, never an artist out with no Undo.
    #[tokio::test]
    async fn an_artist_put_out_and_their_views_change_go_together() {
        let served = cratarr_served::serve::Serve::open(None, &|_| None).unwrap();
        served.accounts.users.set("me", "pw").unwrap();
        let me = cratarr_domain::serve::who::Acting::Account { account: AccountId::from_raw("me"), admin: true, scope: cratarr_domain::serve::who::Scope::Full, home: true };
        let path = cratarr_base::app::commands::Commands::new(Arc::new(Journal::open(None).unwrap()), Some(crate::app::app_serve::testing::log_of(&served)), Arc::new(|| 14));
        // The view's change refused, as a full disk would: a TEMP trigger on the writer's own connection.
        served.userdata.exec_for_tests("CREATE TEMP TRIGGER no_view BEFORE INSERT ON change_log WHEN NEW.kind = 'artist' BEGIN SELECT RAISE(ABORT, 'refused'); END");
        let air = out::Out::on(served.catalogue.clone(), served.userdata.clone(), &cratarr_domain::ids::served::artist(5), "Air");
        assert!(path.run(&cratarr_base::app::requests_base::viewer(&served.accounts, &me), None, &air).await.is_err(), "the view's failure said");
        let left = served.userdata.excluded_artist_list(&AccountId::from_raw("me")).unwrap();
        assert!(left.is_empty(), "not out, as the answer said: {} on the list", left.len());
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;
    use cratarr_crates::app::crates::CrateService;
    use cratarr_media::serve::art::testing::{most_open, stay_open_until_asked};

    /// Three crates' own pictures set at the same moment, as `PUT /api/crates/{id}/image` sets each: never two of them read whole at
    /// once. Counted, not timed: the first stays open until all three have been asked for.
    #[tokio::test]
    async fn crate_pictures_set_at_once_are_read_one_at_a_time() {
        let data = std::env::temp_dir().join(format!("cratarr-crate-pictures-{}", std::process::id()));
        std::fs::create_dir_all(&data).unwrap();
        let (d, playlists) = crate::app::playlists::testing::service_in(None, Some(data.to_string_lossy().into_owned())).await;
        let s = CrateService::new(Arc::new(playlists));
        let who = cratarr_domain::serve::who::Acting::Cratarr;
        let mut ids = Vec::new();
        for genre in ["Jazz", "House", "Dub"] {
            let condition = cratarr_rules::crates::Condition::new("genre", false, cratarr_rules::crates::Value::AnyOf { values: vec![genre.into()] });
            let (id, _) = s.crate_save(None, genre, vec![condition], &who).await.unwrap();
            ids.push(CrateId::from_raw(id));
        }
        let mut picture = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(1200, 900, image::Rgb([200, 30, 30])).write_to(&mut picture, image::ImageFormat::Png).unwrap();
        let picture = picture.into_inner();
        stay_open_until_asked(3);
        let set = |n: usize| s.set_crate_image(&ids[n], picture.clone(), &who);
        let (a, b, c) = tokio::join!(set(0), set(1), set(2));
        assert!(a.is_ok() && b.is_ok() && c.is_ok(), "{a:?} {b:?} {c:?}");
        assert_eq!(most_open(), 1, "open at the same moment");
        for d in [d, data] {
            std::fs::remove_dir_all(&d).ok();
        }
    }
}
