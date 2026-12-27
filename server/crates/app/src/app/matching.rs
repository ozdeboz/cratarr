//! An album matched with a MusicBrainz release (0.9.7, the owner: as Picard does): its own release where its files name
//! one, else the releases MusicBrainz finds by its name and artist, each scored on its tracks: as many, each found by its
//! title with the closest length. Certain where every track is within `release_match::CERTAIN_SECS` and every title its
//! own; likely where every track is found and most lengths are close. What a match gives: the album artist, the release's and the tracks'
//! MusicBrainz ids (`fixes`: written only when an administrator applies them). Matching asks MusicBrainz a few times an
//! album, so it runs as a task, each album's result kept (`UserData::album_match`) and asked again after `AGAIN`. What it decides
//! is the pure core's (SCENARIOS-S3 SE4: `cratarr_domain::release_match`); here it asks, reads and keeps.

#[cfg(test)]
use std::sync::Arc;

#[cfg(test)]
use anyhow::Result;
#[cfg(test)]
use cratarr_records::{app::references_door::Listing, app::references_door::References};
#[cfg(test)]
use cratarr_catalogue::catalogue::identity::Ref;
#[cfg(test)]
use cratarr_domain::facts::RefTrack;

#[cfg(test)]
mod tests {
    use super::*;
            use cratarr_domain::release_match::Match;
    use cratarr_records::app::matching::Found;
    use cratarr_records::app::matching::find_in;
    use cratarr_records::app::matching::kept_or_find_by;
    use cratarr_records::app::matching::running;
    use cratarr_discography::discography_data::UserDataReleaseMatches;

    /// V6 (the review of run 8b, finding 6): the matching an intake card or Health's fixes start is a page's: while background reading
    /// is paused its questions to MusicBrainz still go, and what it found is kept.
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn an_intake_cards_match_goes_while_paused() {
        use cratarr_store::{
            app::switches::BACKGROUND, app::switches::MUSICBRAINZ, app::switches::set_for_tests, app::switches::TEST_STATE,
        };
        static AT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
        static WENT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        fn asking(_: Arc<cratarr_index::serve::library::Library>, _: Arc<dyn References>, _: String, by: cratarr_outside::app::outside::By) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Option<Found>>> + Send>> {
            Box::pin(async move {
                let at = AT.lock().unwrap().clone();
                cratarr_outside::app::musicbrainz::get(at, by).await?.error_for_status()?;
                WENT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                anyhow::Ok(None::<Found>)
            })
        }
        let one = TEST_STATE.write().await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        *AT.lock().unwrap() = format!("http://{}/ws/2/release", listener.local_addr().unwrap());
        cratarr_core::run::spawn(async move { axum::serve(listener, axum::Router::new().route("/ws/2/release", axum::routing::get(|| async { "{}" }))).await.unwrap() });
        let serve = cratarr_served::serve::Serve::open_on(None, &|_| None, std::sync::Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap())).unwrap();
        const ACCOUNT: &str = "matching-while-paused";
        let who = cratarr_domain::serve::who::Who { user: ACCOUNT.into(), admin: true, scope: cratarr_domain::serve::who::Scope::Full, home: true };
        let (musicbrainz, background) = (set_for_tests(&one, MUSICBRAINZ, true), set_for_tests(&one, BACKGROUND, false));
        let kept = kept_or_find_by(&crate::app::app_served::record_reader(&serve), vec!["al-1".to_string()], asking, &cratarr_domain::serve::who::Acting::of(&who)).await;
        for _ in 0..500 {
            if !running(ACCOUNT) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let matched = serve.userdata.album_matches(&["al-1".to_string()]).unwrap();
        set_for_tests(&one, BACKGROUND, background);
        set_for_tests(&one, MUSICBRAINZ, musicbrainz);
        assert!(kept.unwrap().is_empty(), "none kept before");
        assert_eq!(WENT.load(std::sync::atomic::Ordering::SeqCst), 1, "its question went while paused");
        assert!(matched.contains_key("al-1"), "what it found kept");
    }

    /// U8 (the review of 8c/8d, finding 8): a whole finding's matching (Health's "library:musicbrainz", every album lacking ids) asks
    /// behind the pages: while background reading is paused none of its questions go, and nothing is kept. One album alone goes (V6).
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn a_whole_findings_matching_waits_while_paused() {
        use cratarr_store::{
            app::switches::BACKGROUND, app::switches::MUSICBRAINZ, app::switches::set_for_tests, app::switches::TEST_STATE,
        };
        static AT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
        static WENT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        fn asking(_: Arc<cratarr_index::serve::library::Library>, _: Arc<dyn References>, _: String, by: cratarr_outside::app::outside::By) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Option<Found>>> + Send>> {
            Box::pin(async move {
                let at = AT.lock().unwrap().clone();
                cratarr_outside::app::musicbrainz::get(at, by).await?.error_for_status()?;
                WENT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                anyhow::Ok(None::<Found>)
            })
        }
        let one = TEST_STATE.write().await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        *AT.lock().unwrap() = format!("http://{}/ws/2/release", listener.local_addr().unwrap());
        cratarr_core::run::spawn(async move { axum::serve(listener, axum::Router::new().route("/ws/2/release", axum::routing::get(|| async { "{}" }))).await.unwrap() });
        let serve = cratarr_served::serve::Serve::open_on(None, &|_| None, std::sync::Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap())).unwrap();
        const ACCOUNT: &str = "a-findings-matching-while-paused";
        let who = cratarr_domain::serve::who::Who { user: ACCOUNT.into(), admin: true, scope: cratarr_domain::serve::who::Scope::Full, home: true };
        let (musicbrainz, background) = (set_for_tests(&one, MUSICBRAINZ, true), set_for_tests(&one, BACKGROUND, false));
        let albums = vec!["al-1".to_string(), "al-2".to_string(), "al-3".to_string()];
        let kept = kept_or_find_by(&crate::app::app_served::record_reader(&serve), albums.clone(), asking, &cratarr_domain::serve::who::Acting::of(&who)).await;
        for _ in 0..500 {
            if !running(ACCOUNT) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let matched = serve.userdata.album_matches(&albums).unwrap();
        set_for_tests(&one, BACKGROUND, background);
        set_for_tests(&one, MUSICBRAINZ, musicbrainz);
        assert!(kept.unwrap().is_empty());
        assert_eq!(WENT.load(std::sync::atomic::Ordering::SeqCst), 0, "no question went while paused");
        assert!(matched.is_empty(), "nothing kept");
    }

    /// T13.4 (run 10's review, the nits, U8): a whole finding asks behind the pages however many of its albums are matched already:
    /// three asked, two matched a moment ago, one left to ask; while background reading is paused its question does not go, and
    /// nothing is kept of it.
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn a_finding_with_one_album_left_to_match_still_waits_while_paused() {
        use cratarr_store::{
            app::switches::BACKGROUND, app::switches::MUSICBRAINZ, app::switches::set_for_tests, app::switches::TEST_STATE,
        };
        static AT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
        static WENT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        fn asking(_: Arc<cratarr_index::serve::library::Library>, _: Arc<dyn References>, _: String, by: cratarr_outside::app::outside::By) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Option<Found>>> + Send>> {
            Box::pin(async move {
                let at = AT.lock().unwrap().clone();
                cratarr_outside::app::musicbrainz::get(at, by).await?.error_for_status()?;
                WENT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                anyhow::Ok(None::<Found>)
            })
        }
        let one = TEST_STATE.write().await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        *AT.lock().unwrap() = format!("http://{}/ws/2/release", listener.local_addr().unwrap());
        cratarr_core::run::spawn(async move { axum::serve(listener, axum::Router::new().route("/ws/2/release", axum::routing::get(|| async { "{}" }))).await.unwrap() });
        let serve = cratarr_served::serve::Serve::open_on(None, &|_| None, std::sync::Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap())).unwrap();
        const ACCOUNT: &str = "a-findings-last-album-while-paused";
        let who = cratarr_domain::serve::who::Who { user: ACCOUNT.into(), admin: true, scope: cratarr_domain::serve::who::Scope::Full, home: true };
        let albums = vec!["al-1".to_string(), "al-2".to_string(), "al-3".to_string()];
        for a in &albums[..2] {
            serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_album_match(ud_tx, a, None, cratarr_core::app::moment::now_secs())).unwrap();
        }
        let (musicbrainz, background) = (set_for_tests(&one, MUSICBRAINZ, true), set_for_tests(&one, BACKGROUND, false));
        let kept = kept_or_find_by(&crate::app::app_served::record_reader(&serve), albums.clone(), asking, &cratarr_domain::serve::who::Acting::of(&who)).await;
        for _ in 0..500 {
            if !running(ACCOUNT) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let matched = serve.userdata.album_matches(&albums).unwrap();
        set_for_tests(&one, BACKGROUND, background);
        set_for_tests(&one, MUSICBRAINZ, musicbrainz);
        assert!(kept.unwrap().is_empty(), "none kept with a release");
        assert_eq!(WENT.load(std::sync::atomic::Ordering::SeqCst), 0, "the last album's question did not go while paused");
        assert!(!matched.contains_key("al-3"), "nothing kept of it");
    }

    /// CU15.3: matching finds through the door. An untagged album of 9 tracks; a stand-in door whose `find("Glass Harbour", "Tide
    /// Tables")` gives release R, and whose `tracklist(R)` gives 9 tracks within 2 s. Matching it (`kept_or_find`): the match is
    /// certain, kept as today (`album_matches`). Never MusicBrainz asked but through the door.
    #[tokio::test]
    async fn matching_finds_through_the_door() {
        use cratarr_records::{
            app::references_door::About, app::references_door::Asked, app::references_door::Candidate,
            app::references_door::StandIn,
        };
        fn nine() -> Vec<(String, String, i64)> {
            (1..=9).map(|n| (format!("{n:02}.flac"), format!("Tide {n}"), 200 + n)).collect()
        }
        fn tide(_: Arc<cratarr_index::serve::library::Library>, door: Arc<dyn References>, _: String, by: cratarr_outside::app::outside::By) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Option<Found>>> + Send>> {
            Box::pin(async move { find_in(door.as_ref(), &nine(), None, "Glass Harbour", "Tide Tables", by).await })
        }
        let tracks: Vec<RefTrack> = (1..=9).map(|n| RefTrack { side: None, disc: 1, position: n as u32, title: format!("Tide {n}"), length_ms: Some((200 + n) * 1000 + 1_500), recording: Some(format!("rec-{n}")) }).collect();
        let about = About { title: "Tide Tables".into(), artist: "Glass Harbour".into(), year: Some(2012), format: "CD".into(), group: Some("rg-r".into()), by: vec![None; 9], ..About::default() };
        let listing = Listing { tracks, about: Some(about), ..Listing::default() };
        let door = StandIn::new()
            .find("Glass Harbour", "Tide Tables", vec![Candidate { id: "R".into(), score: 100, tracks: Some(9) }])
            .tracklist(Ref::new("musicbrainz", "release", "R"), Some(listing));
        let serve = crate::app::app_serve::testing::with_empty_catalogue();
        let door = door.hand(&serve.outside);
        const ACCOUNT: &str = "matching-through-the-door";
        let who = cratarr_domain::serve::who::Who { user: ACCOUNT.into(), admin: true, scope: cratarr_domain::serve::who::Scope::Full, home: true };
        let kept = kept_or_find_by(&crate::app::app_served::record_reader(&serve), vec!["al-1".to_string()], tide, &cratarr_domain::serve::who::Acting::of(&who)).await;
        for _ in 0..500 {
            if !running(ACCOUNT) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert!(kept.unwrap().is_empty(), "none kept before");
        let matched = serve.userdata.album_matches(&["al-1".to_string()]).unwrap();
        let m: Match = serde_json::from_str(matched["al-1"].1.as_deref().expect("a match kept")).unwrap();
        assert!(m.certain, "every track within 2 s: {m:?}");
        assert_eq!((m.release.as_str(), m.release_group.as_deref(), m.title.as_str()), ("R", Some("rg-r"), "Tide Tables"));
        assert_eq!(door.asked(), [Asked::Find("Glass Harbour".into(), "Tide Tables".into()), Asked::Tracklist(Ref::new("musicbrainz", "release", "R"))]);
        assert!(door.violations().is_empty(), "{:?}", door.violations());
    }
}
