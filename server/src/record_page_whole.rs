//! The Bandcamp page of a record not had, on the server `main` serves: one its artist's linked account lists by its title is a guess
//! (LOOK-4), whichever way the record is made, until its tracks are seen to be the record's (BC-14). The outside services are
//! stand-ins.

use axum::http::{Method, StatusCode};
use cratarr_core::app::reach::stand_ins::{Asked, StandIns};
use cratarr_discography::discography_catalogue::CatalogueReferences;
use cratarr_discover::app::record_page;
use cratarr_domain::ids::served;
use cratarr_records::app::references::READ_KIND;
use serde_json::{Value, json};

use crate::artists_dc3a2::until;
use crate::whole_router::Whole;

/// Glass Harbour, of the library.
const HARBOUR: &str = "1ff00000-0000-4000-8000-0000000000f2";
/// The tracks MusicBrainz lists for each record of theirs the library lacks.
const TRACKS: [&str; 3] = ["Slack Water", "Neap", "Harbour Wall"];
/// Those records: each its release group, its title, and the tracks of the page their Bandcamp account lists it by.
const LACKED: [(&str, &str, [&str; 3]); 3] = [
    ("00000000-0000-4000-8000-0000000000f1", "Harbour Lights", TRACKS),
    ("00000000-0000-4000-8000-0000000000f3", "Low Tide", ["Ebb", "Flow", "Undertow"]),
    ("00000000-0000-4000-8000-0000000000f5", "First Light", ["Dawn", "Neap", "Harbour Wall"]),
];

/// The page the account of `test`'s Glass Harbour lists a record by. Each test's account has its own address: a page read is kept
/// some minutes for the whole process, so another test's reading would answer for it.
fn page(test: &str, title: &str) -> String {
    format!("https://{test}.bandcamp.com{}", path(title))
}

fn path(title: &str) -> String {
    format!("/album/{}", title.to_lowercase().replace(' ', "-"))
}

/// The one release of a release group.
fn release_of(group: &str) -> String {
    group.replace("-8000-", "-9000-")
}

/// MusicBrainz lists the three records, each with one release and no page; the artist's Bandcamp account lists them too.
fn answer(a: &Asked) -> Option<(u16, String)> {
    let asked = |id: &str| a.path.ends_with(id) || a.query.contains(id);
    let one = LACKED.iter().find(|(group, title, _)| asked(group) || asked(&release_of(group)) || a.path == path(title));
    let credit = json!([{ "name": "Glass Harbour", "artist": { "id": HARBOUR, "name": "Glass Harbour" } }]);
    Some(match (a.source, a.path.as_str(), one) {
        ("musicbrainz", "/ws/2/release-group", None) => crate::discover_whole::groups(&LACKED.map(|(group, title, _)| (group, title))),
        ("musicbrainz", "/ws/2/release", Some((group, title, _))) => {
            let release = json!({ "id": release_of(group), "title": title, "status": "Official", "media": [{ "track-count": 3 }], "relations": [] });
            (200, json!({ "releases": [release], "release-count": 1, "release-offset": 0 }).to_string())
        }
        ("musicbrainz", at, Some((group, title, _))) if at.starts_with("/ws/2/release/") => {
            let track = |(n, title): (usize, &&str)| json!({ "id": format!("{group}-{n}"), "position": n + 1, "title": title, "length": 200_000, "recording": { "id": "" }, "artist-credit": credit });
            let tracks: Vec<Value> = TRACKS.iter().enumerate().map(track).collect();
            let media = json!([{ "position": 1, "format": "CD", "tracks": tracks }]);
            (200, json!({ "id": release_of(group), "title": title, "date": "2012", "artist-credit": credit, "release-group": { "id": group }, "media": media }).to_string())
        }
        ("musicbrainz", _, Some((group, title, _))) => (200, json!({ "id": group, "title": title, "relations": [] }).to_string()),
        ("musicbrainz", ..) => cratarr_core::app::recorded::answered("musicbrainz/release-not-found"),
        ("bandcamp", "/", _) => {
            let item = |(_, title, _): &(&str, &str, [&str; 3])| format!(r#"<li><a href="{}"><p class="title">{title}</p></a></li>"#, path(title));
            (200, format!(r#"<ol id="music-grid">{}</ol>"#, LACKED.iter().map(item).collect::<String>()))
        }
        ("bandcamp", _, Some((_, title, tracks))) => {
            let tracks: Vec<Value> = tracks.iter().enumerate().map(|(n, t)| json!({ "track_num": n + 1, "title": t, "duration": 200.4 })).collect();
            let data = json!({ "artist": "Glass Harbour", "current": { "title": title }, "trackinfo": tracks }).to_string();
            (200, format!(r#"<html><body><script data-tralbum="{}"></script></body></html>"#, data.replace('"', "&quot;")))
        }
        _ => (404, String::new()),
    })
}

/// A server with Glass Harbour in its library, linked to their Bandcamp account, and `user` on it; and that user's session. Its records
/// are numbered from `ids`, where no other test's are: a record's reads are jobs of the process's one runner, one a record by its id.
async fn linked(name: &str, user: &str, ids: i64) -> (Whole, StandIns, String) {
    let (w, stand_ins) = crate::discover_whole::with_harbour(name, HARBOUR, answer).await;
    crate::discover_whole::link_harbour(&w, HARBOUR, &format!("https://{name}.bandcamp.com"));
    let cat = w.served.catalogue();
    cat.file().write_blocking(|tx| cat.number_above(tx, ids)).unwrap();
    w.served.accounts.users.create(user, &format!("{user} pw"), false).unwrap();
    let session = w.session(user);
    (w, stand_ins, session)
}

/// The record `path` with `body` opens or asks for, by its id, once what that begins has ended.
async fn made(w: &Whole, session: &str, path: &str, body: Value) -> String {
    let (status, answer) = w.json(session, Method::POST, path, body).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let record = answer["record"].as_str().map(str::to_string).or_else(|| answer["request"]["record"].as_i64().map(served::record));
    let record = record.unwrap_or_else(|| panic!("a record: {answer}"));
    let runs = |kind: &str| crate::runner::runner().running(kind, &record).is_some();
    until("the record's reads", || !runs(READ_KIND) && !runs(record_page::KIND)).await;
    record
}

/// The record's own Bandcamp pages.
fn pages(w: &Whole, record: &str) -> Vec<String> {
    let refs = w.served.catalogue().references_of(record).unwrap();
    refs.into_iter().filter(|(r, _)| r.source == "bandcamp").map(|(r, _)| r.value).collect()
}

/// BC-2: a page a look gave a card by its title alone is a guess, for an open and for a want of it: the record is made by its release
/// group, and a page whose tracks are not the record's never becomes its own.
#[tokio::test]
async fn a_page_known_by_its_title_alone_is_no_records_own() {
    const GUESS: &str = "rp-guess";
    let (w, _stand_ins, curlew) = linked(GUESS, "curlew", 71_000).await;
    crate::discover_whole::looked_again(&w, "curlew").await;
    let (_, shown) = w.json(&curlew, Method::GET, "/api/discover", Value::Null).await;
    let cards = shown["found"]["albums"].as_array().unwrap_or_else(|| panic!("a look: {shown}"));
    let [_, (low, low_tide, _), (first, first_light, _)] = LACKED;
    for title in [low_tide, first_light] {
        assert!(cards.iter().any(|c| c["album"] == title && c["bandcamp"] == json!(page(GUESS, title))), "{title} plays from the account's page: {cards:?}");
    }
    let opened = json!({ "release_group": low, "title": low_tide, "artist": "Glass Harbour", "bandcamp": page(GUESS, low_tide) });
    let opened = made(&w, &curlew, "/api/records/open", opened).await;
    let wanted = json!({ "release_group": first, "album": first_light, "artist": "Glass Harbour", "page": page(GUESS, first_light) });
    let wanted = made(&w, &curlew, "/api/requests/want", wanted).await;
    assert_eq!([pages(&w, &opened), pages(&w, &wanted)], [Vec::<String>::new(), Vec::new()], "opened, wanted");
}

/// BC-14: a record opened, or wanted, with no page is looked for in its artist's linked account once its own read has brought its
/// tracks, and takes the page listed by its title where the tracks are its own. A page of other tracks is read once and is not its
/// own. Opened again, nothing more is asked of Bandcamp.
#[tokio::test]
async fn a_record_opened_takes_the_page_of_its_own_tracks() {
    const OWN: &str = "rp-own";
    let (w, stand_ins, dunlin) = linked(OWN, "dunlin", 72_000).await;
    let [(lights, harbour_lights, _), (low, low_tide, _), (first, first_light, _)] = LACKED;
    for _ in 0..2 {
        for (group, title, own) in [(lights, harbour_lights, vec![page(OWN, harbour_lights)]), (low, low_tide, vec![])] {
            let opened = made(&w, &dunlin, "/api/records/open", json!({ "release_group": group, "title": title, "artist": "Glass Harbour" })).await;
            assert_eq!(pages(&w, &opened), own, "{title}");
        }
    }
    let wanted = json!({ "release_group": first, "album": first_light, "artist": "Glass Harbour" });
    let wanted = made(&w, &dunlin, "/api/requests/want", wanted).await;
    assert_eq!(pages(&w, &wanted), Vec::<String>::new());
    let asked: Vec<String> = stand_ins.asked().into_iter().filter(|a| a.source == "bandcamp").map(|a| a.path).collect();
    assert_eq!(asked, ["/".to_string(), path(harbour_lights), path(low_tide), path(first_light)]);
}
