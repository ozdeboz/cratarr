//! A Bandcamp album played as a preview through the router `main` serves (decision 0071): its tracks as players hold them, each
//! streamed and its cover shown through Cratarr's own addresses. Each test reaches a route no test had reached (0.20's gate:
//! routes-untested.txt).
//!
//! Bandcamp is a stand-in shaped as its album page recorded once (`tests/fixtures/recorded/bandcamp/album-page`, each answer checked
//! beside it as it is given): the album's data in the page's `data-tralbum`, HTML-escaped; its artist, its `current` title, and each
//! track its number, title, length, page (`title_link`) and 128 kbps stream (`file`'s `mp3-128`). The names and addresses are made
//! up. A track that cannot be heard has neither stream nor page here: the stand-in leaves them out.

use crate::whole_router::with_stand_ins::*;

/// Glass Harbour's albums on Bandcamp: one with two tracks to hear and one not, and one with none.
const LIGHTS: &str = "https://glassharbour.bandcamp.com/album/harbour-lights";
const PIER: &str = "https://glassharbour.bandcamp.com/album/silent-pier";

/// An album page as Bandcamp serves it: `title`'s `tracks`, each heard (its page and stream) or not.
fn page(title: &str, tracks: &[(&str, bool)]) -> String {
    let info: Vec<Value> = tracks
        .iter()
        .zip(1..)
        .map(|(&(name, heard), n): (&(&str, bool), u32)| {
            let mut t = json!({ "track_num": n, "title": name, "duration": 200.5 });
            if heard {
                t["title_link"] = json!(format!("/track/track-{n}"));
                t["file"] = json!({ "mp3-128": format!("https://t4.bcbits.com/stream/a{n}/mp3-128/{n}") });
            }
            t
        })
        .collect();
    let data = json!({ "artist": "Glass Harbour", "current": { "title": title }, "trackinfo": info }).to_string();
    format!(r#"<html><body><script data-tralbum="{}"></script></body></html>"#, data.replace('"', "&quot;"))
}

/// The stand-in's answers: the two album pages.
fn answers(a: &Asked) -> Option<(u16, String)> {
    match (a.source, a.path.as_str()) {
        ("bandcamp", "/album/harbour-lights") => Some((200, page("Harbour Lights", &[("Slack Water", true), ("Pilot Light", true), ("Hidden Bonus", false)]))),
        ("bandcamp", "/album/silent-pier") => Some((200, page("Silent Pier", &[("Fog", false)]))),
        _ => None,
    }
}

/// An album's page previewed: its title, artist and page, and its tracks that can be heard as a player holds them, each by its page
/// and number, in order (the one not heard left out); an album none of whose tracks can be heard is refused, saying so. The
/// stand-in's pages are shaped as the recorded one.
#[tokio::test]
async fn a_bandcamp_albums_tracks_are_previewed() {
    // The switches on and Bandcamp held back by nothing, as the process shares them (one test at a time that changes them).
    let _state = cratarr_records::app::references::TestState::set().await;
    let w = Whole::open("bandcamp-preview").await;
    let stand_ins = StandIns::set(Arc::new(answers)).await;
    let me = w.session("me");
    let (status, preview) = w.json(&me, Method::GET, &format!("/api/preview/bandcamp?url={LIGHTS}"), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!((&preview["album"], &preview["artist"], &preview["url"]), (&json!("Harbour Lights"), &json!("Glass Harbour"), &json!(LIGHTS)), "{preview}");
    let heard: Vec<(Value, Value, Value, Value)> = preview["tracks"]
        .as_array()
        .expect("its tracks")
        .iter()
        .map(|t| (t["source"].clone(), t["id"].clone(), t["name"].clone(), t["duration_secs"].clone()))
        .collect();
    let track = |n: u32, name: &str| (json!("bandcamp"), json!(cratarr_outside::bandcamp::track_id(LIGHTS, n)), json!(name), json!(200.5));
    assert_eq!(heard, [track(1, "Slack Water"), track(2, "Pilot Light")], "{preview}");
    let (status, none) = w.json(&me, Method::GET, &format!("/api/preview/bandcamp?url={PIER}"), Value::Null).await;
    assert_eq!((status, &none["error"]), (StatusCode::CONFLICT, &json!("None of its tracks can be heard on Bandcamp.")), "{none}");
    assert_eq!(stand_ins.unlike_recorded(), Vec::<String>::new(), "shaped as Bandcamp's recorded page");
}
