//! A work and a track's Other versions through the router `main` serves (0.10, 0.12, decision 0086): two classical records whose
//! tracks perform works, one work on both, as MusicBrainz's works pass keeps it. Each test reaches a route no test had reached
//! (0.20's gate: routes-untested.txt).
//!
//! MusicBrainz is a stand-in, shaped as its release recorded once with the works' question (`tests/fixtures/recorded/musicbrainz/
//! release-inc-everything-a-card-reads`, each answer checked beside it as it is given): each track's recording performs a work,
//! the work with its composer, the recording its pianist. The names and ids are made up, but Beethoven's. Each work is whole, no
//! movement of another: the recording's works have no parts.
//!
//! Movements (a work's parent and parts) are not covered: they need a real classical release recorded beside Dummy, and a form
//! of question with more than one recording needs its own design first (a looser check than one recording's).

use crate::whole_router::with_stand_ins::*;

/// The composer, as MusicBrainz names him.
const BEETHOVEN: (&str, &str, &str) = ("00000000-0000-4000-8000-0000000f0001", "Ludwig van Beethoven", "Beethoven, Ludwig van");
/// The work both records perform, and those only one does.
const ELISE: (&str, &str) = ("00000000-0000-4000-8000-0000000f0101", "Für Elise, WoO 59");
const RONDO: (&str, &str) = ("00000000-0000-4000-8000-0000000f0102", "Rondo a capriccio, op. 129");
const BAGATELLE: (&str, &str) = ("00000000-0000-4000-8000-0000000f0103", "Bagatelle in G minor, op. 119 no. 1");

/// A record of the library: its release, its pianist (MusicBrainz id, name, sort name), title and year, and its tracks' works.
#[derive(Clone, Copy)]
struct Held {
    release: &'static str,
    pianist: (&'static str, &'static str, &'static str),
    title: &'static str,
    year: &'static str,
    works: [(&'static str, &'static str); 2],
}

/// The two records: Ilse Brandt's (1998) and Tomas Ek's (2011), Für Elise on both, first on the one and last on the other.
const HELD: [Held; 2] = [
    Held {
        release: "00000000-0000-4000-8000-0000000f0201",
        pianist: ("00000000-0000-4000-8000-0000000f0002", "Ilse Brandt", "Brandt, Ilse"),
        title: "Bagatelles",
        year: "1998",
        works: [ELISE, RONDO],
    },
    Held {
        release: "00000000-0000-4000-8000-0000000f0202",
        pianist: ("00000000-0000-4000-8000-0000000f0003", "Tomas Ek", "Ek, Tomas"),
        title: "Late Evening Pieces",
        year: "2011",
        works: [BAGATELLE, ELISE],
    },
];

/// A track's recording's MusicBrainz id: the record's and the track's number in it.
fn recording(record: usize, track: usize) -> String {
    format!("00000000-0000-4000-8000-0000000f03{record}{track}")
}

/// One artist-credit entry.
fn credit((id, name, sort): (&str, &str, &str)) -> Value {
    json!({ "name": name, "joinphrase": "", "artist": { "id": id, "name": name, "sort-name": sort } })
}

/// A relationship of an artist, with its attributes.
fn rel(kind: &str, (id, name, sort): (&str, &str, &str), attributes: &[&str]) -> Value {
    json!({ "type": kind, "target-type": "artist", "direction": "backward", "attributes": attributes, "artist": { "id": id, "name": name, "sort-name": sort } })
}

/// A record's release as the works pass's one question gets it (rec/works.rs's `INC`): credited to its pianist, its genre
/// classical; each track's recording played on the piano by the pianist, a performance of its work, composed by Beethoven.
fn release(r: usize) -> Value {
    let held = HELD[r];
    let tracks: Vec<Value> = (1..)
        .zip(held.works)
        .map(|(t, (work, title)): (usize, (&str, &str))| {
            let performs = json!({ "type": "performance", "target-type": "work", "direction": "forward", "attributes": [],
                "work": { "id": work, "title": title, "relations": [rel("composer", BEETHOVEN, &[])] } });
            json!({ "id": format!("00000000-0000-4000-8000-0000000f04{r}{t}"), "position": t, "number": t.to_string(), "title": title,
                "length": 200_000, "artist-credit": [credit(held.pianist)],
                "recording": { "id": recording(r, t), "title": title, "length": 200_000, "artist-credit": [credit(held.pianist)],
                    "relations": [rel("instrument", held.pianist, &["piano"]), performs] } })
        })
        .collect();
    json!({
        "id": held.release, "title": held.title, "date": held.year, "status": "Official",
        "artist-credit": [credit(held.pianist)],
        "genres": [{ "name": "classical", "count": 3 }],
        "release-group": { "id": format!("00000000-0000-4000-8000-0000000f05{r}0"), "title": held.title, "primary-type": "Album", "secondary-types": [] },
        "media": [{ "position": 1, "format": "CD", "track-count": 2, "tracks": tracks }]
    })
}

/// MusicBrainz's answers: each record's release; anything else as it answers a release it does not know (recorded).
fn answers(a: &Asked) -> Option<(u16, String)> {
    if a.source != "musicbrainz" {
        return None;
    }
    let r = (0..HELD.len()).find(|&r| a.path == format!("/ws/2/release/{}", HELD[r].release));
    Some(r.map_or_else(|| cratarr_core::app::recorded::nothing(a), |r| (200, release(r).to_string())))
}

/// The two records' files in the server's Music, tagged as Picard tags them, the library built; then the works pass, as it runs in
/// the background, has read their releases (one question each), and the classical index kept is let go. Each record's tracks' ids,
/// in order.
async fn plant(w: &Whole, stand_ins: &StandIns) -> [[String; 2]; 2] {
    let mut files = Vec::new();
    for (r, held) in HELD.iter().enumerate() {
        let common = [
            ("albumartist", held.pianist.1),
            ("artist", held.pianist.1),
            ("musicbrainz_albumartistid", held.pianist.0),
            ("musicbrainz_artistid", held.pianist.0),
            ("musicbrainz_albumid", held.release),
            ("composer", BEETHOVEN.1),
            ("genre", "Classical"),
            ("date", held.year),
        ];
        let recordings = [recording(r, 1), recording(r, 2)];
        let tracks: Vec<Vec<(&str, &str)>> = held.works.iter().zip(&recordings).map(|((_, title), rec)| vec![("title", *title), ("musicbrainz_trackid", rec.as_str())]).collect();
        files.extend(crate::credits_dc3a::record_files(&format!("{}/{}", held.pianist.1, held.title), held.title, &common, &tracks));
    }
    crate::credits_dc3a::plant(w, &files);
    let asked = cratarr_records::app::works::pass(&w.served.library, &w.served.catalogue, &w.served.userdata, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
    assert_eq!((asked, stand_ins.count("musicbrainz")), (2, 2), "one question per release: {:?}", stand_ins.asked());
    // The classical index may have been made at the refresh, before the pass (where the crates' facts are built there), and the
    // works facts count in it within a minute: let go, the pages' reads make it afresh with them.
    cratarr_records::app::classical::forget_kept_for_tests();
    let songs = w.served.library.work_songs().unwrap();
    HELD.map(|held| {
        let album = crate::credits_dc3a::album(w, &format!("{}/{}", held.pianist.1, held.title));
        held.works.map(|(_, title)| songs.iter().find(|s| s.album == album && s.title == title).unwrap_or_else(|| panic!("{title} on {album}")).id.clone())
    })
}

/// A work: Für Elise, by Beethoven, no part of another and with no parts, its two recordings the oldest first, each its record's,
/// pianist, year and track; a work the library holds no track of, none. The pass asked MusicBrainz once per release, the page
/// nothing.
#[tokio::test]
async fn a_works_recordings_are_shown_the_oldest_first() {
    let _state = cratarr_records::app::references::TestState::set().await;
    let stand_ins = StandIns::set(Arc::new(answers)).await;
    let w = Whole::open_with_users("works").await;
    let [brandt, ek] = plant(&w, &stand_ins).await;
    let alice = w.session("alice");
    let (status, work) = w.json(&alice, Method::GET, &format!("/api/works/{}", ELISE.0), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{work}");
    let record = |r: usize, song: &str| {
        json!({ "album_id": w.served.library.songs_by_id(&[song.to_string()]).unwrap().pop().expect("the song").album_id, "album": HELD[r].title,
            "performers": [HELD[r].pianist.1], "year": HELD[r].year.parse::<u32>().unwrap(), "tracks": [{ "id": song, "duration_secs": 200.0 }] })
    };
    let composers = json!([{ "key": BEETHOVEN.0, "name": BEETHOVEN.1 }]);
    assert_eq!(work, json!({ "title": ELISE.1, "composers": composers, "parts": [], "recordings": [record(0, &brandt[0]), record(1, &ek[1])] }));
    let (status, none) = w.json(&alice, Method::GET, "/api/works/00000000-0000-4000-8000-0000000f0199", Value::Null).await;
    assert_eq!((status, &none["error"]), (StatusCode::NOT_FOUND, &json!("No such work in the library.")), "{none}");
    assert_eq!(stand_ins.count("musicbrainz"), 2, "the page asks MusicBrainz nothing: {:?}", stand_ins.asked());
}

/// A track's Other versions: Für Elise on Ilse Brandt's record has Tomas Ek's, its work and composer with it; the Rondo, on one
/// record only, has none; a track with no work linked, or of another source, is refused, saying so.
#[tokio::test]
async fn a_tracks_other_versions_are_listed() {
    let _state = cratarr_records::app::references::TestState::set().await;
    let stand_ins = StandIns::set(Arc::new(answers)).await;
    let w = Whole::open_with_users("versions").await;
    let [brandt, ek] = plant(&w, &stand_ins).await;
    let alice = w.session("alice");
    let (status, elise) = w.json(&alice, Method::GET, &format!("/api/tracks/cratarr/{}/versions", brandt[0]), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{elise}");
    assert_eq!((&elise["work"], &elise["composers"]), (&json!({ "mbid": ELISE.0, "title": ELISE.1 }), &json!([{ "key": BEETHOVEN.0, "name": BEETHOVEN.1 }])));
    let versions = elise["versions"].as_array().unwrap_or_else(|| panic!("{elise}"));
    let read: Vec<Value> = versions.iter().map(|v| json!([v["source"], v["id"], v["title"], v["artist"], v["album"], v["year"], v["performers"]])).collect();
    assert_eq!(read, [json!(["cratarr", ek[1], ELISE.1, "Tomas Ek", HELD[1].title, 2011, ["Tomas Ek"]])], "{elise}");
    let (status, rondo) = w.json(&alice, Method::GET, &format!("/api/tracks/cratarr/{}/versions", brandt[1]), Value::Null).await;
    assert_eq!((status, &rondo["work"]["mbid"], &rondo["versions"]), (StatusCode::OK, &json!(RONDO.0), &json!([])), "{rondo}");
    for path in ["/api/tracks/cratarr/no-such-track/versions".to_string(), format!("/api/tracks/subsonic/{}/versions", brandt[0])] {
        let (status, refused) = w.json(&alice, Method::GET, &path, Value::Null).await;
        assert_eq!((status, &refused["error"]), (StatusCode::NOT_FOUND, &json!("This track has no work linked.")), "{path}: {refused}");
    }
}
