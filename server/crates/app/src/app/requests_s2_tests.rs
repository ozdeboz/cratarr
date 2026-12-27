//! SCENARIOS-S2: no loop of background reads. On staging after 0.18's first start, every library build began an arrival job and a
//! record's own reads for every record held in Incoming (1,197); their writes built the library again, and the reads MusicBrainz
//! refused recorded nothing, so every round read them all again: 6,023 `record:reads` jobs and 173 matchings in ~25 minutes at 100%
//! CPU. Here MusicBrainz refuses with a 403 (out of reach: no turn held, so the tests run at its pace, 1.1 s an ask). Folder 1 is the
//! Incoming library; each test's catalogue numbers its records above a floor of its own.
use std::sync::Arc;
use std::time::Duration;
use super::testing::served;
use cratarr_base::app::base_data::BaseData;

/// S2.4 (red first): an album's matching refused by MusicBrainz keeps its attempt; asked again within the backoff, no matching
/// begins for it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
async fn a_refused_matching_waits_its_backoff() {
    use cratarr_records::app::references_door::References;
    use cratarr_store::{
        app::switches::BACKGROUND, app::switches::MUSICBRAINZ, app::switches::set_for_tests, app::switches::TEST_STATE,
    };
    static AT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
    static WENT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    fn refused(_: Arc<cratarr_index::serve::library::Library>, _: Arc<dyn References>, _: String, _: cratarr_outside::app::outside::By) -> std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<Option<cratarr_records::app::matching::Found>>> + Send>> {
        Box::pin(async {
            WENT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let at = AT.lock().unwrap().clone();
            cratarr_outside::app::musicbrainz::get(at, cratarr_outside::app::outside::By::for_tests()).await?.error_for_status()?;
            anyhow::Ok(None)
        })
    }
    let one = TEST_STATE.write().await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    *AT.lock().unwrap() = format!("http://{}/ws/2/release", listener.local_addr().unwrap());
    let refuse = axum::routing::get(|| async { (axum::http::StatusCode::FORBIDDEN, "") });
    cratarr_core::run::spawn(async move { axum::serve(listener, axum::Router::new().route("/ws/2/release", refuse)).await.unwrap() });
    let serve = served(84_000);
    const ACCOUNT: &str = "matching-refused";
    let who = cratarr_domain::serve::who::Who { user: ACCOUNT.into(), admin: true, scope: cratarr_domain::serve::who::Scope::Full, home: true };
    let (musicbrainz, background) = (set_for_tests(&one, MUSICBRAINZ, true), set_for_tests(&one, BACKGROUND, false));
    let album = "al-84001".to_string();
    for round in 0..3 {
        cratarr_records::app::matching::kept_or_find_for_tests(&crate::app::app_served::record_reader(&serve), vec![album.clone()], refused, &cratarr_domain::serve::who::Acting::of(&who)).await.unwrap();
        for _ in 0..500 {
            if !cratarr_records::app::matching::running(ACCOUNT) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(WENT.load(std::sync::atomic::Ordering::SeqCst), 1, "round {round}: one matching asked, none again within its backoff");
    }
    let kept = serve.userdata.refusal(&cratarr_records::app::matching::refusal_key(&album)).unwrap();
    set_for_tests(&one, BACKGROUND, background);
    set_for_tests(&one, MUSICBRAINZ, musicbrainz);
    assert_eq!(kept.map(|(_, times)| times), Some(1), "its refusal kept, once");
}

/// S2.7 (red first): a source switched off is no refusal. Matching asked twice while MusicBrainz is off begins nothing, asks nothing
/// and keeps no refusal; switched on, the album is asked at once (no wait doubled by the days it was off).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
async fn a_switched_off_source_keeps_no_refusal() {
    use cratarr_records::app::references_door::References;
    use cratarr_store::{
        app::switches::BACKGROUND, app::switches::is_on, app::switches::MUSICBRAINZ, app::switches::set_for_tests,
        app::switches::TEST_STATE,
    };
    static WENT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    /// As the door finds: switched off, it fails as MusicBrainz' own check says; on, it asks (counted) and finds nothing.
    fn finding(_: Arc<cratarr_index::serve::library::Library>, _: Arc<dyn References>, _: String, _: cratarr_outside::app::outside::By) -> std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<Option<cratarr_records::app::matching::Found>>> + Send>> {
        Box::pin(async {
            anyhow::ensure!(is_on(MUSICBRAINZ), "MusicBrainz is switched off");
            WENT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            anyhow::Ok(None)
        })
    }
    let one = TEST_STATE.write().await;
    let serve = served(86_000);
    const ACCOUNT: &str = "matching-switched-off";
    let who = cratarr_domain::serve::who::Who { user: ACCOUNT.into(), admin: true, scope: cratarr_domain::serve::who::Scope::Full, home: true };
    let (musicbrainz, background) = (set_for_tests(&one, MUSICBRAINZ, false), set_for_tests(&one, BACKGROUND, false));
    let album = "al-86001".to_string();
    let acting = cratarr_domain::serve::who::Acting::of(&who);
    let reader = crate::app::app_served::record_reader(&serve);
    let ask = || cratarr_records::app::matching::kept_or_find_for_tests(&reader, vec![album.clone()], finding, &acting);
    let settle = || async {
        for _ in 0..500 {
            if !cratarr_records::app::matching::running(ACCOUNT) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    for _ in 0..2 {
        ask().await.unwrap();
        settle().await;
    }
    let kept = serve.userdata.refusal(&cratarr_records::app::matching::refusal_key(&album)).unwrap();
    let off_asked = WENT.load(std::sync::atomic::Ordering::SeqCst);
    set_for_tests(&one, MUSICBRAINZ, true);
    ask().await.unwrap();
    settle().await;
    let on_asked = WENT.load(std::sync::atomic::Ordering::SeqCst);
    set_for_tests(&one, BACKGROUND, background);
    set_for_tests(&one, MUSICBRAINZ, musicbrainz);
    assert_eq!(kept, None, "switched off: no refusal kept");
    assert_eq!(off_asked, 0, "switched off: nothing asked");
    assert_eq!(on_asked, 1, "switched on: asked at once");
}
