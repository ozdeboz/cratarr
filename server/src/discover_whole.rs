//! One's Discover through the router `main` serves: a suggestion said no to or hidden, an artist said no to, the exclusions listed
//! and taken back, a suggestion wanted, Discover looked up again. The suggestions are a look's, kept as a look keeps them. The
//! outside services are stand-ins: MusicBrainz answers as it did when asked for the releases of a release group it does not have
//! (`tests/fixtures/recorded`, releases-of-an-unknown-group: a 404 with its JSON body), the suggestion's group made up; any other ask
//! is refused. A want's MusicBrainz asks are counted, a look with no service connected asks none. Each test reaches routes no test
//! had reached (0.20's gate: routes-untested.txt).

use axum::http::{Method, StatusCode};
use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_core::app::reach::stand_ins::{Asked, StandIns};
use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueReferences};
use cratarr_domain::ids::{AccountId, AlbumKey, served};
use serde_json::{Value, json};

use crate::whole_router::Whole;
use cratarr_discover::discover_data::DiscoverData;

/// A release group's id, the suggestion's.
const GROUP: &str = "00000000-0000-4000-8000-0000000000d1";

/// The one suggestion's key.
fn key() -> AlbumKey {
    AlbumKey::of(Some(GROUP), "Glass Harbour", "Harbour Lights")
}

/// A server with alice and bob on it, alice's last look having suggested one album, Glass Harbour's Harbour Lights.
async fn with_a_suggestion(name: &str) -> Whole {
    suggested(Whole::open(name).await)
}

/// `w` with alice and bob on it, alice's last look having suggested one album, Glass Harbour's Harbour Lights.
fn suggested(w: Whole) -> Whole {
    w.served.accounts.users.create("alice", "alice pw", false).unwrap();
    w.served.accounts.users.create("bob", "bob pw", false).unwrap();
    let suggestion = json!({
        "key": key().as_str(), "album": "Harbour Lights", "artist": "Glass Harbour", "artist_key": "glass harbour", "year": 2012,
        "release_group": GROUP, "cover": null, "links": [], "new_artist": true, "why": [], "sources": ["listenbrainz"], "bandcamp": null,
        "artist_mbid": null, "credited": [], "artist_photo": false,
    });
    serde_json::from_value::<cratarr_discover::app::discover::Suggestion>(suggestion.clone()).expect("a suggestion as a look keeps it");
    let found = json!({ "at": 1, "albums": [suggestion], "notes": [] });
    w.served.userdata.file().write_blocking(|ud_tx| w.served.userdata.set_discover_found(ud_tx, &AccountId::from_raw("alice"), 1, &found.to_string())).unwrap();
    w
}

/// MusicBrainz's list of an artist's release groups, as it answers for it: each an id and a title, an album of 2012.
pub(crate) fn groups(of: &[(&str, &str)]) -> (u16, String) {
    let group = |(id, title): &(&str, &str)| json!({ "id": id, "title": title, "primary-type": "Album", "secondary-types": [], "first-release-date": "2012-05-01" });
    let list: Vec<Value> = of.iter().map(group).collect();
    (200, json!({ "release-group-count": list.len(), "release-group-offset": 0, "release-groups": list }).to_string())
}

/// MusicBrainz's answer to `a`: an artist's release groups with `groups`, a release's search with `releases`; any one release it lacks.
fn musicbrainz(a: &Asked, groups: (u16, String), releases: (u16, String)) -> (u16, String) {
    match (a.source, a.path.as_str()) {
        ("musicbrainz", "/ws/2/release-group") => groups,
        ("musicbrainz", "/ws/2/release") => releases,
        ("musicbrainz", _) => cratarr_core::app::recorded::answered("musicbrainz/release-not-found"),
        _ => (404, String::new()),
    }
}

/// A server of its own, `name`, with Glass Harbour (`harbour`, their id at MusicBrainz) and a record of theirs in its library. The outside
/// services answer by `answers`, MusicBrainz's web service too.
pub(crate) async fn with_harbour(name: &str, harbour: &str, answers: impl Fn(&Asked) -> Option<(u16, String)> + Send + Sync + 'static) -> (Whole, StandIns) {
    let stand_ins = StandIns::set(std::sync::Arc::new(answers)).await.with_musicbrainz_ws();
    let w = Whole::open_own_with_data(name).await;
    crate::artists_dc3a2::more(&w, &crate::artists_dc3a2::by_id("Glass Harbour/Night Ferry", "Night Ferry", "Glass Harbour", Some(harbour), 2));
    (w, stand_ins)
}

/// Glass Harbour of `w`'s library (`with_harbour`), linked to their Bandcamp account at `page`.
pub(crate) fn link_harbour(w: &Whole, harbour: &str, page: &str) {
    let cat = w.served.catalogue();
    let artist = cat.library_artist_of(Some(harbour), "").unwrap().expect("Glass Harbour, of the library");
    let account = Ref::new("bandcamp", "artist", page);
    assert!(cat.file().write_blocking(|tx| cat.set_reference(tx, &served::artist(artist), &account, "link")).unwrap());
}

/// `user`'s look, or what an open of Discover reads for it, to its end.
pub(crate) async fn look_ended(user: &str) {
    let ended = || crate::runner::runner().of(user).iter().any(|t| t.kind == cratarr_discover::app::discover::KIND && t.finished.is_some());
    crate::artists_dc3a2::until("the look's end", ended).await;
}

/// Discover looked up again for `user`, to the look's end.
pub(crate) async fn looked_again(w: &Whole, user: &str) {
    let (status, started) = w.json(&w.session(user), Method::POST, "/api/discover/refresh", Value::Null).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{started}");
    look_ended(user).await;
}

/// `user`'s exclusions: (album key, how) and the artists' (name, key).
async fn excluded(w: &Whole, user: &str) -> (Vec<(String, String)>, Vec<(String, String)>) {
    let (status, answer) = w.json(&w.session(user), Method::GET, "/api/discover/excluded", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let pairs = |list: &str, a: &str, b: &str| answer[list].as_array().unwrap().iter().map(|e| (e[a].as_str().unwrap().to_string(), e[b].as_str().unwrap().to_string())).collect();
    (pairs("albums", "key", "how"), pairs("artists", "artist", "key"))
}

/// An exclusion taken back by `asked` (`key` an album's, `artist` an artist's key).
async fn take_back(w: &Whole, user: &str, asked: (&str, &str)) {
    let url = reqwest::Url::parse_with_params("http://cratarr/api/discover/excluded", [asked]).unwrap();
    let (status, answer) = w.json(&w.session(user), Method::DELETE, &format!("{}?{}", url.path(), url.query().unwrap()), Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
}

/// A suggestion said no to is excluded, alice's alone, with its undo; taken back, it is excluded no more. One she was never
/// suggested is refused.
#[tokio::test]
async fn a_suggestion_said_no_to_is_excluded_and_taken_back() {
    let w = with_a_suggestion("dc-no").await;
    let (status, no) = w.json(&w.session("alice"), Method::POST, "/api/discover/no", json!({ "key": key().as_str() })).await;
    assert_eq!((status, no["undo"].as_str()), (StatusCode::OK, Some(format!("du:no:{}", key().as_str()).as_str())), "{no}");
    assert_eq!(excluded(&w, "alice").await, (vec![(key().as_str().to_string(), "no".to_string())], vec![]));
    assert_eq!(excluded(&w, "bob").await, (vec![], vec![]), "alice's, not bob's");
    let (status, refused) = w.json(&w.session("bob"), Method::POST, "/api/discover/no", json!({ "key": key().as_str() })).await;
    assert!(status.is_client_error(), "never suggested to bob: {status} {refused}");
    take_back(&w, "alice", ("key", key().as_str())).await;
    assert_eq!(excluded(&w, "alice").await, (vec![], vec![]));
}

/// A suggestion hidden is excluded as hidden, its artist not held against it.
#[tokio::test]
async fn a_suggestion_hidden_is_excluded_its_artist_not() {
    let w = with_a_suggestion("dc-hide").await;
    let (status, hidden) = w.json(&w.session("alice"), Method::POST, "/api/discover/hide", json!({ "key": key().as_str() })).await;
    assert_eq!((status, hidden["undo"].as_str()), (StatusCode::OK, Some(format!("du:hidden:{}", key().as_str()).as_str())), "{hidden}");
    assert_eq!(excluded(&w, "alice").await, (vec![(key().as_str().to_string(), "hidden".to_string())], vec![]));
}

/// An artist said no to is left out by the name it was said to, alice's alone; taken back by their key, left out no more.
#[tokio::test]
async fn an_artist_said_no_to_is_left_out_and_taken_back() {
    let w = with_a_suggestion("dc-artist").await;
    let (status, no) = w.json(&w.session("alice"), Method::POST, "/api/discover/artist/Glass%20Harbour/not", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{no}");
    assert!(no["undo"].as_str().is_some_and(|u| u.starts_with("du:artist:")), "{no}");
    let (albums, artists) = excluded(&w, "alice").await;
    assert_eq!((albums.len(), artists.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>()), (0, vec!["Glass Harbour"]));
    assert_eq!(excluded(&w, "bob").await, (vec![], vec![]), "alice's, not bob's");
    take_back(&w, "alice", ("artist", &artists[0].1)).await;
    assert_eq!(excluded(&w, "alice").await, (vec![], vec![]));
}

/// The stand-ins' answer to an ask of `source` at `path`: MusicBrainz' 404 for the releases of a group it does not have, as
/// recorded; any other ask refused.
fn answer(source: &str, _path: &str) -> Option<(u16, String)> {
    (source == "musicbrainz").then(|| cratarr_core::app::recorded::answered("musicbrainz/releases-of-an-unknown-group"))
}

/// A server as `with_a_suggestion`'s with its data folder, as `main` has one, its outside services the stand-ins (`answer`): what a
/// request or a look asks of them is counted, never sent.
async fn with_a_suggestion_and_data(name: &str) -> (Whole, cratarr_core::app::reach::stand_ins::StandIns) {
    let stand_ins = cratarr_core::app::reach::stand_ins::StandIns::set(std::sync::Arc::new(|a: &cratarr_core::app::reach::stand_ins::Asked| answer(a.source, &a.path))).await;
    (suggested(Whole::open_own_with_data(name).await), stand_ins)
}

/// A suggestion wanted: alice's request for its album, approved at once with no one's yes, under her room (AL02), the record's
/// read begun beside it, asking MusicBrainz alone; wanted again, the same request.
#[tokio::test]
async fn a_suggestion_wanted_is_requested() {
    let (w, stand_ins) = with_a_suggestion_and_data("dc-want").await;
    let alice = w.session("alice");
    let want = || w.json(&alice, Method::POST, "/api/discover/want", json!({ "key": key().as_str() }));
    let (status, wanted) = want().await;
    assert_eq!(status, StatusCode::OK, "{wanted}");
    let r = &wanted["request"];
    assert_eq!((r["user"].as_str(), r["album"].as_str(), r["artist"].as_str(), r["release_group"].as_str()), (Some("alice"), Some("Harbour Lights"), Some("Glass Harbour"), Some(GROUP)), "{wanted}");
    assert_eq!(r["status"], "approved", "no approval per request: {wanted}");
    assert_ne!(r["fetched"].as_str(), Some(cratarr_requests::app::requests::WAITS_FOR_ROOM), "under her room, not waiting: {wanted}");
    assert_eq!(wanted["task"]["kind"], "record:read", "{wanted}");
    let (status, again) = want().await;
    assert_eq!((status, &again["request"]["id"]), (StatusCode::OK, &r["id"]), "the open request is the answer: {again}");
    assert!(stand_ins.asked().iter().all(|a| a.source == "musicbrainz"), "{:?}", stand_ins.asked());
}

/// Discover looked up again: answered at once with the look's task, which ends without a fault and keeps a new look in place of
/// the last; with no listening service connected and an empty library, nothing is asked of any.
#[tokio::test]
async fn discover_is_looked_up_again() {
    let (w, stand_ins) = with_a_suggestion_and_data("dc-refresh").await;
    // An account of this test's own, with alice's last look: the runner's tasks are the whole process's, and another test counts hers.
    let robin = AccountId::from_raw("robin");
    w.served.accounts.users.create("robin", "robin pw", false).unwrap();
    let (at, last) = w.served.userdata.discover_found(&AccountId::from_raw("alice")).unwrap().expect("alice's last look");
    w.served.userdata.file().write_blocking(|ud_tx| w.served.userdata.set_discover_found(ud_tx, &robin, at, &last)).unwrap();
    let (status, started) = w.json(&w.session("robin"), Method::POST, "/api/discover/refresh", Value::Null).await;
    assert_eq!((status, started["task"]["kind"].as_str()), (StatusCode::ACCEPTED, Some("discover")), "{started}");
    let looked = || w.served.userdata.discover_found(&robin).unwrap().is_some_and(|(at, _)| at != 1);
    for _ in 0..100 {
        if looked() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(looked(), "a new look kept");
    let (_, tasks) = w.json(&w.session("robin"), Method::GET, "/api/tasks", Value::Null).await;
    let task = tasks["tasks"].as_array().unwrap().iter().find(|t| t["id"] == started["task"]["id"]).cloned().unwrap_or_default();
    assert!(task["error"].is_null(), "{tasks}");
    assert_eq!(stand_ins.asked(), [], "nothing asked");
}

/// LOOK-1: a look while MusicBrainz is busy keeps what an earlier look learnt of a record (its tracks, its length, its pages) and
/// marks it owed, so it is asked again before the next look.
#[tokio::test]
async fn a_look_musicbrainz_does_not_answer_keeps_what_was_learnt() {
    const GH: &str = "1ff00000-0000-4000-8000-0000000000d2";
    const PAGE: &str = "https://glassharbour.bandcamp.com/album/harbour-lights";
    // An artist of the library, whose other record MusicBrainz lists: the look's one suggestion, as the look before had it.
    let answers = |a: &Asked| Some(musicbrainz(a, groups(&[(GROUP, "Harbour Lights")]), cratarr_core::app::recorded::answered("musicbrainz/busy")));
    let (w, stand_ins) = with_harbour("dc-owed", GH, answers).await;
    w.served.accounts.users.create("wren", "wren pw", false).unwrap();
    let links = json!([{ "name": "Bandcamp", "url": PAGE }, { "name": "YouTube", "url": "https://www.youtube.com/watch?v=harbour" }]);
    let before = json!({
        "key": key().as_str(), "album": "Harbour Lights", "artist": "Glass Harbour", "artist_key": "glass harbour", "release_group": GROUP,
        "links": links, "new_artist": false, "why": [], "bandcamp": PAGE, "track_count": 9, "length_secs": 3060,
    });
    let wren = AccountId::from_raw("wren");
    let found = json!({ "at": 1, "albums": [before], "notes": [] });
    w.served.userdata.file().write_blocking(|ud_tx| w.served.userdata.set_discover_found(ud_tx, &wren, 1, &found.to_string())).unwrap();
    looked_again(&w, "wren").await;
    let (at, kept) = w.served.userdata.discover_found(&wren).unwrap().expect("a look kept");
    let kept: Value = serde_json::from_str(&kept).unwrap();
    assert!(at != 1 && kept["albums"].as_array().is_some_and(|a| a.len() == 1), "a new look, of the same record: {kept}");
    let card = &kept["albums"][0];
    assert!(stand_ins.asked().iter().any(|a| a.path == "/ws/2/release"), "MusicBrainz was asked for it: {:?}", stand_ins.asked());
    assert_eq!((&card["track_count"], &card["length_secs"], &card["bandcamp"]), (&json!(9), &json!(3060), &json!(PAGE)), "{card}");
    let heard_at: Vec<&Value> = card["links"].as_array().unwrap().iter().filter(|l| l["name"] == "Bandcamp" || l["name"] == "YouTube" || l["name"] == "Search YouTube").collect();
    assert_eq!(heard_at, links.as_array().unwrap().iter().collect::<Vec<_>>(), "where it is heard, as learnt: {card}");
    assert_eq!(card["owed"], json!(true), "asked again: {card}");
}

/// LOOK-1: three records in a row not answered end a look's questions to MusicBrainz. The rest are owed as those are, to the job that
/// asks again, and Discover says that what is missing follows.
#[tokio::test]
async fn a_look_ends_where_musicbrainz_answers_nothing_and_says_so() {
    const HARBOUR: &str = "1ff00000-0000-4000-8000-0000000000d3";
    const LANTERN: &str = "1ff00000-0000-4000-8000-0000000000d4";
    // Two artists of the library, each with three records it lacks.
    let answers = |a: &Asked| {
        let of = if a.query.contains(HARBOUR) { 'a' } else { 'b' };
        let lacked = [1, 2, 3].map(|n| (format!("00000000-0000-4000-8000-00000000{of}00{n}"), format!("Low Tide {of}{n}")));
        Some(musicbrainz(a, groups(&lacked.each_ref().map(|(id, title)| (id.as_str(), title.as_str()))), (500, String::new())))
    };
    let (w, stand_ins) = with_harbour("dc-nothing", HARBOUR, answers).await;
    w.served.accounts.users.create("dipper", "dipper pw", false).unwrap();
    crate::artists_dc3a2::more(&w, &crate::artists_dc3a2::by_id("Paper Lantern/First Light", "First Light", "Paper Lantern", Some(LANTERN), 2));
    looked_again(&w, "dipper").await;
    let (_, shown) = w.json(&w.session("dipper"), Method::GET, "/api/discover", Value::Null).await;
    let cards = shown["found"]["albums"].as_array().unwrap_or_else(|| panic!("a look: {shown}"));
    let owed = cards.iter().filter(|c| c["owed"] == json!(true)).count();
    let asked: std::collections::BTreeSet<String> = stand_ins.asked().into_iter().filter(|a| a.path == "/ws/2/release").map(|a| a.query).collect();
    let follows = "MusicBrainz didn't answer for every album. The missing tracks and links follow by themselves.";
    assert_eq!((cards.len(), owed, asked.len(), &shown["found"]["notes"]), (6, 6, 3, &json!([follows])), "{asked:?}");
}

/// The stand-ins answer as MusicBrainz does: a want's read asks for the releases of the suggestion's release group, which MusicBrainz
/// does not have (its id made up), answered as the 404 recorded from the service (`recorded`).
#[test]
fn discovers_stand_in_answers_as_recorded() {
    let (status, body) = answer("musicbrainz", "/ws/2/release").expect("answered");
    let made: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    assert_eq!((status, cratarr_core::app::recorded::unlike(&made, &cratarr_core::app::recorded::recorded("musicbrainz/releases-of-an-unknown-group"))), (404, Vec::<String>::new()));
}
