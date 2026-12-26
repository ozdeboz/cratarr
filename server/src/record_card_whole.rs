//! A waiting record's card through the router `main` serves: its "Which release" row's Confirm of a guess. Each test reaches routes
//! no test had reached (0.20's gate: routes-untested.txt).
//!
//! The guesses are kept as the arrival's search keeps them (`arrival_job`: a reference whose `how` is "search", not confirmed). What
//! a reference newly kept begins (its record's own reads, RN2.2) asks MusicBrainz for the guessed release, which it does not have
//! (its id made up): the stand-in answers as MusicBrainz did when asked so (`tests/fixtures/recorded`, release-not-found), a 404 with
//! its JSON body. No other source is asked.

use cratarr_catalogue::catalogue::identity::Ref;

use crate::whole_router::with_stand_ins::*;
use cratarr_discography::discography_catalogue::DiscographyCatalogue;

/// The release MusicBrainz' search guessed, and the master Discogs' did.
const RELEASE: &str = "c1d2e3f4-0000-4000-8000-000000000071";
const MASTER: &str = "4401";

/// Untitled Shore by Kite Theory, two tracks, its files naming no release, in the server's Music: its record's id.
fn plant(w: &Whole) -> String {
    let common = [("albumartist", "Kite Theory"), ("artist", "Kite Theory")];
    crate::credits_dc3a::plant(w, &crate::credits_dc3a::record_files("Kite Theory/Untitled Shore", "Untitled Shore", &common, &[vec![], vec![]]));
    crate::credits_dc3a::album(w, "Kite Theory/Untitled Shore")
}

/// The stand-ins' answer to an ask of `source` at `path`: MusicBrainz' 404 for a release it does not have, as recorded; any other
/// ask refused.
fn answer(source: &str, _path: &str) -> Option<(u16, String)> {
    (source == "musicbrainz").then(|| cratarr_core::app::recorded::answered("musicbrainz/release-not-found"))
}

/// A guess confirmed from the card: answered with the card, MusicBrainz' release the record's reference by hand; Discogs' guess
/// confirmed after it refused as changed since, nothing kept.
#[tokio::test]
async fn a_records_guess_is_confirmed_from_its_card() {
    let _state = cratarr_records::app::references::TestState::set().await;
    let _stand_ins = StandIns::set(Arc::new(|a: &Asked| answer(a.source, &a.path))).await.with_musicbrainz_ws();
    let w = Whole::open("card-confirm").await;
    let record = plant(&w);
    let cat = w.served.catalogue();
    for r in [Ref::new("musicbrainz", "release", RELEASE), Ref::new("discogs", "master", MASTER)] {
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &record, &r, "search")).unwrap(), "the guess kept");
    }
    let me = w.session("me");
    let path = format!("/api/albums/cratarr/{record}/card/confirm");
    let (status, card) = w.json(&me, Method::POST, &path, json!({ "source": "musicbrainz", "kind": "release", "value": RELEASE })).await;
    assert_eq!(status, StatusCode::OK, "{card}");
    assert_eq!((&card["album"], &card["title"]), (&json!(record), &json!("Untitled Shore")), "{card}");
    let kept = || {
        let mut rows: Vec<(String, String, String)> = cat.references_of(&record).unwrap().into_iter().map(|(r, row)| (r.source, r.value, row.how)).collect();
        rows.sort();
        rows
    };
    let by_hand = kept();
    assert!(by_hand.contains(&("musicbrainz".into(), RELEASE.into(), "hand".into())), "{by_hand:?}");
    let (status, refused) = w.json(&me, Method::POST, &path, json!({ "source": "discogs", "kind": "master", "value": MASTER })).await;
    assert_eq!(status, StatusCode::CONFLICT, "{refused}");
    assert_eq!(kept(), by_hand, "nothing kept");
}

/// The stand-ins answer as MusicBrainz does: the reads a Confirm begins ask after the guessed release, which MusicBrainz does not have
/// (its id made up), answered as the 404 recorded from the service (`recorded`).
#[test]
fn the_cards_stand_in_answers_as_recorded() {
    let (status, body) = answer("musicbrainz", &format!("/ws/2/release/{RELEASE}")).expect("answered");
    let made: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    assert_eq!((status, cratarr_core::app::recorded::unlike(&made, &cratarr_core::app::recorded::recorded("musicbrainz/release-not-found"))), (404, Vec::<String>::new()));
}
