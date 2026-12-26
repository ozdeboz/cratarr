//! A Subsonic app through the router `main` serves (`/rest/{method}`, decisions 0045 and 0051): what it asks first, the library
//! it browses, its stars, bookmarks, queues and plays. Each test reaches routes no test had reached (0.20's gate:
//! routes-untested.txt). Every Subsonic answer is a 200; a failure says itself in the body, so each answer is read for its status.

use axum::body::Body;
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::whole_router::Whole;

/// Subsonic's `method` asked by `me`'s app with `query`: the answer's body, the 200 every answer has.
async fn ask(w: &Whole, method: &str, query: &str) -> Value {
    let path = format!("/rest/{method}.view?u=me&p=pw&v=1.16.1&c=Feishin&f=json&{query}");
    let (status, answer) = w.send(("accept", "application/json"), Method::GET, &path, Body::empty()).await;
    assert_eq!(status, StatusCode::OK, "{method}: {answer}");
    answer["subsonic-response"].clone()
}

/// As `ask`, said ok.
async fn ok(w: &Whole, method: &str, query: &str) -> Value {
    let answer = ask(w, method, query).await;
    assert_eq!(answer["status"], "ok", "{method}?{query}: {answer}");
    answer
}

/// As `ask`, said failed: its error's code.
async fn failed(w: &Whole, method: &str, query: &str) -> u64 {
    let answer = ask(w, method, query).await;
    assert_eq!(answer["status"], "failed", "{method}?{query}: {answer}");
    answer["error"]["code"].as_u64().expect("a code")
}

/// A server whose library holds three albums: Björk's Homogenic (1997, Electronic, three tracks), The Orb's Adventures Beyond
/// the Ultraworld (1991, Ambient, two) and Aphex Twin's Selected Ambient Works (1992, Ambient, one). Its files are in its Music
/// folder, each holding its title.
async fn with_a_library(name: &str) -> Whole {
    let w = Whole::open(name).await;
    let albums = [
        ("Björk", "Homogenic", "1997", "Electronic", &["Hunter", "Jóga", "Bachelorette"][..]),
        ("The Orb", "Adventures Beyond the Ultraworld", "1991", "Ambient", &["Little Fluffy Clouds", "Supernova"][..]),
        ("Aphex Twin", "Selected Ambient Works", "1992", "Ambient", &["Xtal"][..]),
    ];
    let mut rows = Vec::new();
    for (artist, album, year, genre, titles) in albums {
        for (n, title) in titles.iter().enumerate() {
            let track = rows.len() as i64 + 1;
            let rel = format!("{artist}/{album} ({year})/{:02} {title}.flac", n + 1);
            std::fs::create_dir_all(w.dir().join(&rel).parent().unwrap()).unwrap();
            std::fs::write(w.dir().join(&rel), title).unwrap();
            let number = (n + 1).to_string();
            let tags = [("title", *title), ("artist", artist), ("album", album), ("tracknumber", number.as_str()), ("date", year), ("genre", genre)];
            rows.push(cratarr_catalogue::serve::library::testing::row(track, &rel, &tags));
        }
    }
    cratarr_discography::serve::served_library::refresh(&w.served.library, &[cratarr_discography::serve::served_library::FolderRows { folder: cratarr_domain::ids::FolderKey::of_row(0), root: w.dir().display().to_string(), rows }], &Default::default()).unwrap();
    w
}

/// The library's songs by title: (title, id).
async fn songs(w: &Whole) -> Vec<(String, String)> {
    let all = ok(w, "search3", "query=&songCount=500").await;
    all["searchResult3"]["song"].as_array().unwrap().iter().map(|s| (s["title"].as_str().unwrap().to_string(), s["id"].as_str().unwrap().to_string())).collect()
}

/// The id of the song titled `title`.
async fn song(w: &Whole, title: &str) -> String {
    songs(w).await.into_iter().find(|(t, _)| t == title).unwrap_or_else(|| panic!("{title} in the library")).1
}

/// `list`'s members' `field`, in order.
fn each(list: &Value, field: &str) -> Vec<String> {
    list.as_array().unwrap_or_else(|| panic!("a list: {list}")).iter().map(|x| x[field].as_str().unwrap_or_else(|| panic!("{field} in {x}")).to_string()).collect()
}

/// An app's first questions: the licence valid, the OpenSubsonic extensions Cratarr has, whether a scan runs; a wrong password
/// refused with Subsonic's code for it.
#[tokio::test]
async fn an_apps_first_questions_are_answered() {
    let w = Whole::open("subsonic-first").await;
    assert_eq!(ok(&w, "getLicense", "").await["license"]["valid"], true);
    let extensions = each(&ok(&w, "getOpenSubsonicExtensions", "").await["openSubsonicExtensions"], "name");
    assert_eq!(extensions, ["formPost", "indexBasedQueue", "playbackReport"]);
    assert_eq!(ok(&w, "getScanStatus", "").await["scanStatus"]["scanning"], false, "nothing being read");
    let path = "/rest/getLicense.view?u=me&p=wrong&v=1.16.1&c=Feishin&f=json";
    let (status, answer) = w.send(("accept", "application/json"), Method::GET, path, Body::empty()).await;
    assert_eq!((status, &answer["subsonic-response"]["error"]["code"]), (StatusCode::OK, &json!(40)), "{answer}");
}

/// The artists by letter, both ways an app asks (`getArtists`, the folder-based `getIndexes`); `getIndexes` with nothing new
/// since the app's copy answers without them; an artist with its albums, an unknown one not found.
#[tokio::test]
async fn an_app_browses_the_artists() {
    let w = with_a_library("subsonic-artists").await;
    for (method, key) in [("getArtists", "artists"), ("getIndexes", "indexes")] {
        let index = ok(&w, method, "").await[key].clone();
        assert_eq!(each(&index["index"], "name"), ["A", "B", "O"], "{method}: The Orb under O, its article ignored");
        assert_eq!(index["ignoredArticles"], "The A An");
        let letters: Vec<Vec<String>> = index["index"].as_array().unwrap().iter().map(|l| each(&l["artist"], "name")).collect();
        assert_eq!(letters, [vec!["Aphex Twin"], vec!["Björk"], vec!["The Orb"]], "{method}");
    }
    let since = ok(&w, "getIndexes", "").await["indexes"]["lastModified"].as_i64().unwrap();
    let unchanged = ok(&w, "getIndexes", &format!("ifModifiedSince={since}")).await;
    assert_eq!((unchanged["indexes"]["lastModified"].as_i64(), unchanged["indexes"].get("index")), (Some(since), None), "nothing new: no index sent");
    let orb = ok(&w, "getArtists", "").await["artists"]["index"][2]["artist"][0]["id"].as_str().unwrap().to_string();
    let artist = ok(&w, "getArtist", &format!("id={orb}")).await["artist"].clone();
    assert_eq!((artist["name"].as_str(), artist["albumCount"].as_u64()), (Some("The Orb"), Some(1)));
    assert_eq!(each(&artist["album"], "name"), ["Adventures Beyond the Ultraworld"]);
    assert_eq!(failed(&w, "getArtist", "id=ar-999999").await, 70);
    assert_eq!(failed(&w, "getArtist", "").await, 10, "no id");
}

/// The album lists: by name, by year, by genre, both the id-based form and the folder-based one (each album a directory of its
/// artist); the genres with their counts and a genre's songs; an unknown list type refused.
#[tokio::test]
async fn an_app_lists_the_albums_and_the_genres() {
    let w = with_a_library("subsonic-albums").await;
    let by_name = ok(&w, "getAlbumList2", "type=alphabeticalByName").await["albumList2"]["album"].clone();
    assert_eq!(each(&by_name, "name"), ["Adventures Beyond the Ultraworld", "Homogenic", "Selected Ambient Works"]);
    let by_year = ok(&w, "getAlbumList2", "type=byYear&fromYear=1990&toYear=1992").await["albumList2"]["album"].clone();
    assert_eq!(each(&by_year, "name"), ["Adventures Beyond the Ultraworld", "Selected Ambient Works"]);
    let ambient = ok(&w, "getAlbumList2", "type=byGenre&genre=Ambient").await["albumList2"]["album"].clone();
    let mut ambient = each(&ambient, "artist");
    ambient.sort();
    assert_eq!(ambient, ["Aphex Twin", "The Orb"], "the Ambient albums only");
    let folders = ok(&w, "getAlbumList", "type=alphabeticalByName&size=1").await["albumList"]["album"].clone();
    let first = &folders[0];
    assert_eq!((folders.as_array().unwrap().len(), first["isDir"].as_bool(), first["title"].as_str()), (1, Some(true), Some("Adventures Beyond the Ultraworld")));
    assert_eq!(first["parent"], by_name[0]["artistId"], "a directory of its artist");
    assert_eq!(failed(&w, "getAlbumList2", "type=sideways").await, 0);
    assert_eq!(failed(&w, "getAlbumList2", "type=byYear&fromYear=1990").await, 10, "a year range wants both ends");

    let genres = ok(&w, "getGenres", "").await["genres"]["genre"].clone();
    let mut counts: Vec<(String, u64, u64)> = genres.as_array().unwrap().iter().map(|g| (g["value"].as_str().unwrap().to_string(), g["songCount"].as_u64().unwrap(), g["albumCount"].as_u64().unwrap())).collect();
    counts.sort();
    assert_eq!(counts, [("Ambient".to_string(), 3, 2), ("Electronic".to_string(), 3, 1)]);
    let mut ambient_songs = each(&ok(&w, "getSongsByGenre", "genre=Ambient").await["songsByGenre"]["song"], "title");
    ambient_songs.sort();
    assert_eq!(ambient_songs, ["Little Fluffy Clouds", "Supernova", "Xtal"]);
    assert_eq!(ok(&w, "getSongsByGenre", "genre=Ambient&count=1&offset=1").await["songsByGenre"]["song"].as_array().unwrap().len(), 1, "a page of one");
    assert_eq!(failed(&w, "getSongsByGenre", "").await, 10, "no genre");
}

/// A search, both forms an app may use (`search3`, the older `search2`): the artists, albums and songs a word finds, each by its
/// count; a word that finds nothing finds nothing.
#[tokio::test]
async fn an_app_searches_both_ways() {
    let w = with_a_library("subsonic-search").await;
    for (method, key) in [("search3", "searchResult3"), ("search2", "searchResult2")] {
        let found = ok(&w, method, "query=ambient").await[key].clone();
        assert_eq!(each(&found["album"], "name"), ["Selected Ambient Works"], "{method}");
        let clouds = ok(&w, method, "query=clouds").await[key].clone();
        assert_eq!((each(&clouds["song"], "title"), each(&clouds["artist"], "name")), (vec!["Little Fluffy Clouds".to_string()], vec![]), "{method}");
        let orb = ok(&w, method, "query=orb&songCount=1").await[key].clone();
        assert_eq!((each(&orb["artist"], "name"), orb["song"].as_array().unwrap().len()), (vec!["The Orb".to_string()], 1), "{method}: its songs, one asked");
        let none = ok(&w, method, "query=zeppelin").await[key].clone();
        assert!([&none["artist"], &none["album"], &none["song"]].iter().all(|l| l.as_array().unwrap().is_empty()), "{method}: {none}");
    }
}

/// Random songs, as many as asked, of a genre or years when asked, each once; never more than the library holds.
#[tokio::test]
async fn an_app_picks_random_songs() {
    let w = with_a_library("subsonic-random").await;
    let three = each(&ok(&w, "getRandomSongs", "size=3").await["randomSongs"]["song"], "id");
    assert_eq!((three.len(), three.iter().collect::<std::collections::HashSet<_>>().len()), (3, 3), "three, each once");
    let mut all = each(&ok(&w, "getRandomSongs", "size=50").await["randomSongs"]["song"], "title");
    all.sort();
    assert_eq!(all, ["Bachelorette", "Hunter", "Jóga", "Little Fluffy Clouds", "Supernova", "Xtal"], "the library, no more");
    let mut electronic = each(&ok(&w, "getRandomSongs", "size=10&genre=Electronic").await["randomSongs"]["song"], "title");
    electronic.sort();
    assert_eq!(electronic, ["Bachelorette", "Hunter", "Jóga"]);
    let early = each(&ok(&w, "getRandomSongs", "size=10&fromYear=1992&toYear=1992").await["randomSongs"]["song"], "title");
    assert_eq!(early, ["Xtal"], "1992 only");
}

/// Stars by `star` and `unstar`: a song by `id`, an album and an artist by their own parameters or by `id` (the folder-based
/// form); the older `getStarred` lists them as `getStarred2` does, and an unstarred one is gone from it.
#[tokio::test]
async fn an_app_stars_and_unstars() {
    let w = with_a_library("subsonic-star").await;
    let hunter = song(&w, "Hunter").await;
    let got = ok(&w, "getSong", &format!("id={hunter}")).await["song"].clone();
    let (album, artist) = (got["albumId"].as_str().unwrap().to_string(), got["artistId"].as_str().unwrap().to_string());
    ok(&w, "star", &format!("id={hunter}&albumId={album}")).await;
    ok(&w, "star", &format!("id={artist}")).await;
    let starred = ok(&w, "getStarred", "").await["starred"].clone();
    assert_eq!((each(&starred["song"], "id"), each(&starred["album"], "id"), each(&starred["artist"], "id")), (vec![hunter.clone()], vec![album.clone()], vec![artist.clone()]));
    assert!(starred["song"][0]["starred"].is_string(), "said when: {starred}");
    ok(&w, "unstar", &format!("id={hunter}&id={album}")).await;
    let left = ok(&w, "getStarred", "").await["starred"].clone();
    assert_eq!((left["song"].as_array().unwrap().len(), left["album"].as_array().unwrap().len(), each(&left["artist"], "id")), (0, 0, vec![artist.clone()]), "{left}");
    ok(&w, "unstar", &format!("artistId={artist}")).await;
    assert!(ok(&w, "getStarred", "").await["starred"]["artist"].as_array().unwrap().is_empty());
}

/// A bookmark is kept at its place with its comment, listed with its song, moved by a second one, and deleted; a song not in the
/// library is not found.
#[tokio::test]
async fn an_app_keeps_bookmarks() {
    let w = with_a_library("subsonic-bookmarks").await;
    let (jóga, xtal) = (song(&w, "Jóga").await, song(&w, "Xtal").await);
    ok(&w, "createBookmark", &format!("id={jóga}&position=61000&comment=the%20strings")).await;
    ok(&w, "createBookmark", &format!("id={xtal}&position=5000")).await;
    ok(&w, "createBookmark", &format!("id={xtal}&position=9000")).await;
    let marks = ok(&w, "getBookmarks", "").await["bookmarks"]["bookmark"].clone();
    let mut kept: Vec<(String, u64, String, String)> = marks
        .as_array()
        .unwrap()
        .iter()
        .map(|b| (b["entry"]["title"].as_str().unwrap().to_string(), b["position"].as_u64().unwrap(), b["comment"].as_str().unwrap().to_string(), b["username"].as_str().unwrap().to_string()))
        .collect();
    kept.sort();
    assert_eq!(kept, [("Jóga".into(), 61000, "the strings".into(), "me".into()), ("Xtal".into(), 9000, String::new(), "me".into())], "one per song, the last place");
    ok(&w, "deleteBookmark", &format!("id={jóga}")).await;
    let left = ok(&w, "getBookmarks", "").await["bookmarks"]["bookmark"].clone();
    let left: Vec<&str> = left.as_array().unwrap().iter().map(|b| b["entry"]["title"].as_str().unwrap()).collect();
    assert_eq!(left, ["Xtal"]);
    assert_eq!(failed(&w, "createBookmark", "id=tr-999999&position=1").await, 70);
    assert_eq!(failed(&w, "createBookmark", &format!("id={xtal}")).await, 10, "no position");
}

/// An app's play queue saved and given back, by the song that plays (`savePlayQueue`) and by its place (`savePlayQueueByIndex`),
/// each form reading what the other saved.
#[tokio::test]
async fn an_app_saves_its_queue_both_ways() {
    let w = with_a_library("subsonic-queue").await;
    let (hunter, jóga) = (song(&w, "Hunter").await, song(&w, "Jóga").await);
    assert_eq!(ok(&w, "savePlayQueue", &format!("id={hunter}&id={jóga}&current={jóga}&position=1500")).await["status"], "ok");
    let q = ok(&w, "getPlayQueue", "").await["playQueue"].clone();
    assert_eq!((q["current"].as_str(), q["position"].as_u64(), q["changedBy"].as_str()), (Some(jóga.as_str()), Some(1500), Some("Feishin")));
    assert_eq!(each(&q["entry"], "id"), [hunter.clone(), jóga.clone()]);
    let by_index = ok(&w, "getPlayQueueByIndex", "").await["playQueueByIndex"].clone();
    assert_eq!((by_index["currentIndex"].as_u64(), by_index["username"].as_str()), (Some(1), Some("me")), "the same queue by its place");
    ok(&w, "savePlayQueueByIndex", &format!("id={jóga}&id={hunter}&id={jóga}&currentIndex=2&position=700")).await;
    let again = ok(&w, "getPlayQueueByIndex", "").await["playQueueByIndex"].clone();
    assert_eq!((again["currentIndex"].as_u64(), again["position"].as_u64(), again["entry"].as_array().unwrap().len()), (Some(2), Some(700), 3), "the second copy plays");
    assert_eq!(ok(&w, "getPlayQueue", "").await["playQueue"]["current"], jóga.as_str(), "by id: its song");
    assert_eq!(failed(&w, "savePlayQueueByIndex", &format!("id={hunter}&currentIndex=1")).await, 10, "not a place in it");
}

/// What an app plays, by its reports (OpenSubsonic's playbackReport): playing, it is what `getNowPlaying` names, by the app;
/// stopped past half, it counts a play and is gone from now playing; a report of no song refused.
#[tokio::test]
async fn an_app_reports_what_plays() {
    let w = with_a_library("subsonic-report").await;
    let xtal = song(&w, "Xtal").await;
    assert!(ok(&w, "getNowPlaying", "").await["nowPlaying"]["entry"].as_array().is_none_or(Vec::is_empty), "nothing yet");
    ok(&w, "reportPlayback", &format!("mediaId={xtal}&mediaType=song&positionMs=1000&state=playing")).await;
    let now = ok(&w, "getNowPlaying", "").await["nowPlaying"]["entry"].clone();
    assert_eq!((each(&now, "id"), now[0]["username"].as_str(), now[0]["playerName"].as_str()), (vec![xtal.clone()], Some("me"), Some("Feishin")), "{now}");
    ok(&w, "reportPlayback", &format!("mediaId={xtal}&mediaType=song&positionMs=150000&state=stopped")).await;
    assert!(ok(&w, "getNowPlaying", "").await["nowPlaying"]["entry"].as_array().is_none_or(Vec::is_empty), "stopped: gone");
    assert_eq!(ok(&w, "getSong", &format!("id={xtal}")).await["song"]["playCount"], 1, "past half: a play");
    assert_eq!(failed(&w, "reportPlayback", "mediaId=tr-999999&mediaType=song&positionMs=0&state=playing").await, 70);
    assert_eq!(failed(&w, "reportPlayback", &format!("mediaId={xtal}&mediaType=song&positionMs=0&state=dancing")).await, 0);
}

/// What online services know, answered from the library alone (decision 0036): an artist's similar artists and a song's similar
/// songs, never itself, each from the library; an album's info; no top songs; an unknown artist or album not found.
#[tokio::test]
async fn what_online_services_know_is_answered_from_the_library() {
    let w = with_a_library("subsonic-info").await;
    let supernova = song(&w, "Supernova").await;
    let got = ok(&w, "getSong", &format!("id={supernova}")).await["song"].clone();
    let (album, artist) = (got["albumId"].as_str().unwrap().to_string(), got["artistId"].as_str().unwrap().to_string());
    let library: Vec<String> = songs(&w).await.into_iter().map(|(_, id)| id).collect();
    for (method, key) in [("getArtistInfo", "artistInfo"), ("getArtistInfo2", "artistInfo2")] {
        let similar = each(&ok(&w, method, &format!("id={artist}")).await[key]["similarArtist"], "id");
        assert!(!similar.contains(&artist), "{method}: never itself");
        assert_eq!(failed(&w, method, "id=ar-999999").await, 70, "{method}");
    }
    for (method, key) in [("getSimilarSongs", "similarSongs"), ("getSimilarSongs2", "similarSongs2")] {
        let similar = each(&ok(&w, method, &format!("id={supernova}&count=5")).await[key]["song"], "id");
        assert!(similar.len() <= 5 && !similar.contains(&supernova) && similar.iter().all(|s| library.contains(s)), "{method}: {similar:?}");
    }
    for (method, key) in [("getAlbumInfo", "albumInfo"), ("getAlbumInfo2", "albumInfo")] {
        assert!(ok(&w, method, &format!("id={album}")).await[key].is_object(), "{method}");
        assert_eq!(failed(&w, method, "id=al-999999").await, 70, "{method}");
    }
    assert_eq!(ok(&w, "getTopSongs", "artist=The%20Orb").await["topSongs"]["song"], json!([]));
}

/// Subsonic's `method` asked as `ask` asks it, its answer as it comes: a picture's or a file's status, headers and bytes.
async fn raw(w: &Whole, method: &str, query: &str) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    use tower::ServiceExt;
    let path = format!("/rest/{method}.view?u=me&p=pw&v=1.16.1&c=Feishin&f=json&{query}");
    let answer = w.router.clone().oneshot(axum::http::Request::builder().uri(path).body(Body::empty()).unwrap()).await.unwrap();
    let (status, headers) = (answer.status(), answer.headers().clone());
    (status, headers, axum::body::to_bytes(answer.into_body(), 1 << 24).await.unwrap().to_vec())
}

/// An album's cover, its folder's cover file as it is, asked by the album or by one of its songs; an album with none answers 404,
/// as Subsonic's apps take it.
#[tokio::test]
async fn an_app_shows_an_albums_cover() {
    let w = with_a_library("subsonic-cover").await;
    let picture = b"\xff\xd8\xff\xe0 Homogenic's cover".to_vec();
    std::fs::write(w.dir().join("Björk/Homogenic (1997)/cover.jpg"), &picture).unwrap();
    let hunter = song(&w, "Hunter").await;
    let album = ok(&w, "getSong", &format!("id={hunter}")).await["song"]["albumId"].as_str().unwrap().to_string();
    for id in [&album, &hunter] {
        let (status, headers, bytes) = raw(&w, "getCoverArt", &format!("id={id}")).await;
        assert_eq!((status, headers["content-type"].to_str().unwrap()), (StatusCode::OK, "image/jpeg"), "by {id}");
        assert_eq!(bytes, picture, "by {id}: the file as it is");
    }
    let xtal = song(&w, "Xtal").await;
    assert_eq!(raw(&w, "getCoverArt", &format!("id={xtal}")).await.0, StatusCode::NOT_FOUND, "no cover");
    assert_eq!(failed(&w, "getCoverArt", "").await, 10, "no id");
}

/// A song downloaded is its file as it is, as an attachment; a song not in the library not found.
#[tokio::test]
async fn an_app_downloads_a_song() {
    let w = with_a_library("subsonic-download").await;
    let jóga = song(&w, "Jóga").await;
    let (status, headers, bytes) = raw(&w, "download", &format!("id={jóga}")).await;
    assert_eq!((status, bytes.as_slice()), (StatusCode::OK, "Jóga".as_bytes()), "the file as it is");
    assert!(headers["content-disposition"].to_str().unwrap().starts_with("attachment"), "{headers:?}");
    assert_eq!(failed(&w, "download", "id=tr-999999").await, 70);
}

/// An app's playlists are its account's own (decision 0051): each listed by its name with its owner and its songs' count, one
/// deleted gone, another account's never listed.
#[tokio::test]
async fn an_app_lists_its_accounts_playlists() {
    let w = Whole::open_with_users("subsonic-playlists").await;
    w.served.accounts.users.set_app_password("alice", "alice's app").unwrap();
    assert!(ok(&w, "getPlaylists", "").await["playlists"]["playlist"].as_array().unwrap().is_empty(), "none yet");
    ok(&w, "createPlaylist", "name=Night%20drive").await;
    let gone = ok(&w, "createPlaylist", "name=Gone").await["playlist"]["id"].as_str().unwrap().to_string();
    ok(&w, "deletePlaylist", &format!("id={gone}")).await;
    let path = "/rest/createPlaylist.view?u=alice&p=alice%27s%20app&v=1.16.1&c=Feishin&f=json&name=Alice%27s%20mix";
    let (status, made) = w.send(("accept", "application/json"), Method::GET, path, Body::empty()).await;
    assert_eq!((status, &made["subsonic-response"]["status"]), (StatusCode::OK, &json!("ok")), "{made}");
    let lists = ok(&w, "getPlaylists", "").await["playlists"]["playlist"].clone();
    let lists: Vec<(&str, u64, &str)> = lists.as_array().unwrap().iter().map(|p| (p["name"].as_str().unwrap(), p["songCount"].as_u64().unwrap(), p["owner"].as_str().unwrap())).collect();
    assert_eq!(lists, [("Night drive", 0, "me")], "its own, the deleted one gone, alice's not");
}
