//! Discover's looks by night (LOOK-5) on the server `main` serves: for each account by itself, each record asked for once, Bandcamp
//! never (BC-1); what an account's open reads after one, through the router; and a night MusicBrainz does not answer in. The outside
//! services are stand-ins.

use std::time::Duration;

use axum::http::{Method, StatusCode};
use cratarr_core::app::reach::stand_ins::{Asked, StandIns};
use cratarr_core::run::clock::Clock;
use cratarr_core::run::job::Job;
use cratarr_discover::app::night::Looks;
use cratarr_discover::discover_data::DiscoverData;
use cratarr_domain::ids::AccountId;
use cratarr_domain::lookups::Looked;
use cratarr_outside::app::outside::Source;
use serde_json::{Value, json};

use crate::whole_router::Whole;

/// Glass Harbour, of the library, and the record of theirs it lacks.
const HARBOUR: &str = "1ff00000-0000-4000-8000-0000000000e2";
const GROUP: &str = "00000000-0000-4000-8000-0000000000e1";
const PAGE: &str = "https://glassharbour.bandcamp.com/album/harbour-lights";

/// MusicBrainz lists the record lacked, and a release of three tracks with no page; the artist's Bandcamp account lists it too.
fn answer(a: &Asked) -> Option<(u16, String)> {
    Some(match (a.source, a.path.as_str()) {
        ("musicbrainz", "/ws/2/release-group") => crate::discover_whole::groups(&[(GROUP, "Harbour Lights")]),
        ("musicbrainz", "/ws/2/release") => {
            let release = json!({ "id": "00000000-0000-4000-8000-0000000000e3", "status": "Official", "media": [{ "track-count": 3 }], "relations": [] });
            (200, json!({ "releases": [release], "release-count": 1, "release-offset": 0 }).to_string())
        }
        // Its links, asked for its picture: none.
        ("musicbrainz", group) if group.ends_with(GROUP) => (200, json!({ "id": GROUP, "title": "Harbour Lights", "relations": [] }).to_string()),
        ("bandcamp", "/") => (200, r#"<ol id="music-grid"><li><a href="/album/harbour-lights"><p class="title">Harbour Lights</p></a></li></ol>"#.to_string()),
        _ => (404, String::new()),
    })
}

/// A server with Glass Harbour in its library, linked to their Bandcamp account, and `users` on it, each with a look made at `last` that
/// found nothing. ListenBrainz takes `slow` to say how many listen to a look's records, which are asked for after it.
async fn looked(name: &str, users: &[&str], last: i64, slow: Duration) -> (Whole, StandIns) {
    let answers = move |a: &Asked| {
        if a.path.contains("popularity/release-group") {
            std::thread::sleep(slow);
        }
        answer(a)
    };
    let (w, stand_ins) = crate::discover_whole::with_harbour(name, HARBOUR, answers).await;
    crate::discover_whole::link_harbour(&w, HARBOUR, "https://glassharbour.bandcamp.com");
    for user in users {
        w.served.accounts.users.create(user, &format!("{user} pw"), false).unwrap();
        let found = json!({ "at": last, "albums": [], "notes": [] }).to_string();
        w.served.userdata.file().write_blocking(|tx| w.served.userdata.set_discover_found(tx, &AccountId::from_raw(*user), last, &found)).unwrap();
    }
    (w, stand_ins)
}

/// The account's look as kept.
fn kept(w: &Whole, user: &str) -> Value {
    let (_, json) = w.served.userdata.discover_found(&AccountId::from_raw(user)).unwrap().expect("a look kept");
    serde_json::from_str(&json).unwrap()
}

/// The night's looks for `users`, whose last was made at `last`, begun so many seconds after midnight where they are.
async fn night(w: &Whole, users: &[&str], last: i64, time: i64) {
    let looks = crate::app::start::night_looks(&w.app).expect("a server with its own library");
    let looks = Looks { clock: Clock::at(20_000 * 86_400 + time), zone: |_| 0, ..looks };
    let accounts = users.iter().map(|u| (AccountId::from_raw(*u), Looked { at: last, nights: 0 })).collect();
    looks.go(accounts, Job::for_tests(), &|_, _, _| {}).await.unwrap();
}

/// Two at night.
const TWO: i64 = 2 * 3600;

/// LOOK-5: a night looks for each account by itself: a new look, the first of its nights, its records' tracks there. A record two
/// accounts have a card of is asked for once, and Bandcamp is asked nothing. Opened after it, Discover reads the page the artist's
/// account lists, for whoever opened it, in the same look; MusicBrainz is asked for the record no more, and the nights count from none.
#[tokio::test]
async fn a_night_looks_by_itself_and_an_open_reads_the_pages() {
    let last = cratarr_core::app::moment::now_secs() - 20 * 3600;
    let (w, stand_ins) = looked("dc-night", &["linnet", "siskin"], last, Duration::ZERO).await;
    night(&w, &["linnet", "siskin"], last, TWO).await;
    let count = |source: &str, path: &str| stand_ins.asked().iter().filter(|a| a.source == source && (path.is_empty() || a.path == path)).count();
    for user in ["linnet", "siskin"] {
        let look = kept(&w, user);
        let card = &look["albums"][0];
        assert_eq!((look["at"].as_i64() > Some(last), &look["nights"]), (true, &json!(1)), "{user}'s, made by itself: {look}");
        assert_eq!((&card["album"], &card["track_count"], &card["bandcamp"]), (&json!("Harbour Lights"), &json!(3), &Value::Null), "{user}'s card: {card}");
    }
    assert_eq!((count("musicbrainz", "/ws/2/release"), count("bandcamp", "")), (1, 0), "the record once, Bandcamp never: {:?}", stand_ins.asked());
    let made = kept(&w, "linnet")["at"].clone();
    let (status, opened) = w.json(&w.session("linnet"), Method::POST, "/api/discover/open", Value::Null).await;
    assert_eq!((status, &opened["task"]["kind"]), (StatusCode::OK, &json!("discover")), "{}", opened["task"]);
    crate::discover_whole::look_ended("linnet").await;
    let look = kept(&w, "linnet");
    assert_eq!((&look["at"], &look["nights"], &look["albums"][0]["bandcamp"]), (&made, &Value::Null, &json!(PAGE)), "the same look, its page read: {look}");
    assert_eq!((count("musicbrainz", "/ws/2/release"), count("bandcamp", "")), (1, 1), "the artist's account once: {:?}", stand_ins.asked());
}

/// LOOK-5: a night MusicBrainz does not answer in leaves the look before it as it was.
#[tokio::test]
async fn a_night_not_answered_leaves_the_last_look() {
    let last = cratarr_core::app::moment::now_secs() - 20 * 3600;
    let (w, stand_ins) = looked("dc-night-away", &["dunnock", "pipit"], last, Duration::ZERO).await;
    let before = kept(&w, "dunnock");
    let turn = |hold: bool| {
        let outside = w.app.outside();
        if hold {
            outside.turn(Source::MusicBrainz).hold_for(Duration::from_secs(3600));
        }
        outside.turn(Source::MusicBrainz).paused_until().is_some()
    };
    night(&w, &["pipit"], last, TWO).await;
    assert_eq!(kept(&w, "pipit")["nights"], json!(1), "answered: looked for");
    assert!(turn(true), "MusicBrainz's turn holds");
    stand_ins.clear();
    night(&w, &["dunnock"], last, TWO).await;
    assert_eq!(kept(&w, "dunnock"), before, "not answered: the last look stands");
    assert!(!stand_ins.asked().iter().any(|a| a.source == "musicbrainz"), "{:?}", stand_ins.asked());
}

/// LOOK-5: a night goes by the clock. After four it reads no artist's list and makes its looks of those kept; a look on its way at six
/// is kept with the records it has not asked for owed, and none begins after it: that account's last look stands.
#[tokio::test]
async fn a_night_goes_by_the_clock() {
    let last = cratarr_core::app::moment::now_secs() - 20 * 3600;
    let (w, stand_ins) = looked("dc-night-clock", &["linnet", "siskin", "pipit"], last, Duration::from_secs(8)).await;
    let count = |path: &str| stand_ins.asked().iter().filter(|a| a.source == "musicbrainz" && a.path == path).count();
    night(&w, &["linnet"], last, 4 * 3600 + 1800).await;
    let look = kept(&w, "linnet");
    assert_eq!((count("/ws/2/release-group"), &look["nights"], &look["albums"]), (0, &json!(1), &json!([])), "half past four: {look}");
    night(&w, &["linnet"], look["at"].as_i64().unwrap(), TWO).await;
    let look = kept(&w, "linnet");
    assert_eq!((count("/ws/2/release-group"), &look["albums"][0]["track_count"]), (1, &json!(3)), "at two, its list read: {look}");
    stand_ins.clear();
    let before = kept(&w, "pipit");
    night(&w, &["siskin", "pipit"], last, 6 * 3600 - 5).await;
    let look = kept(&w, "siskin");
    let card = &look["albums"][0];
    assert_eq!((&look["nights"], &card["album"], &card["owed"]), (&json!(1), &json!("Harbour Lights"), &json!(true)), "at six: {look}");
    assert_eq!((count("/ws/2/release"), kept(&w, "pipit")), (0, before), "{:?}", stand_ins.asked());
}
