//! A file imported into an account through the router `main` serves (decision 0067, step 4), on Cratarr's own library
//! (SCENARIOS-DC1b LC11's world, `lists_dc1b`): a listening history exported elsewhere read into the account's history, and taken
//! out again. Nothing of the file is kept; no outside service is asked. Each test reaches routes no test had reached (0.20's gate:
//! routes-untested.txt).

use axum::body::Body;
use axum::http::{Method, StatusCode};
use cratarr_domain::ids::AccountId;
use serde_json::{Value, json};

use crate::lists_dc1b::world;
use cratarr_listening::app::listening_data::ListeningData;

/// Until every file import has ended.
async fn imports_ended() {
    for _ in 0..100 {
        if crate::runner::runner().rows().iter().all(|r| r.kind != "import:file") {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("a file import still runs");
}

/// Last.fm's history as the export tools write it (CSV) imported by alice and taken out again: Night Ferry's track 3 found in the
/// library and kept as heard, from a file; a listen of nothing the library holds left out; the undo takes them out once.
#[tokio::test]
async fn a_history_file_is_imported_and_taken_out() {
    let l = world("import-file").await;
    let (alice, cookie) = (AccountId::from_raw("alice"), l.w.session("alice"));
    let csv = "Glass Harbour,Night Ferry,Track 3,01 Mar 2025 10:00\nNobody,Nothing,Nowhere,01 Mar 2025 11:00\n";
    let (status, started) = l.w.send(("cookie", &cookie), Method::POST, "/api/import/file?name=scrobbles.csv", Body::from(csv)).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{started}");
    assert_eq!(started["task"]["kind"], "import:file", "{started}");
    imports_ended().await;
    let heard = |who: &AccountId| l.w.served.userdata.heard_since(who, 0).unwrap().into_iter().map(|h| (h.song, h.context)).collect::<Vec<_>>();
    assert_eq!(heard(&alice), [(l.night_song.clone(), Some("file:lastfm".to_string()))], "the one the library holds, heard from a file");
    let (status, removed) = l.w.json(&cookie, Method::DELETE, "/api/import/file?from=lastfm", Value::Null).await;
    assert_eq!((status, removed), (StatusCode::OK, json!({ "removed": 1 })));
    assert!(heard(&alice).is_empty(), "taken out");
    assert_eq!(l.w.json(&cookie, Method::DELETE, "/api/import/file?from=lastfm", Value::Null).await.1, json!({ "removed": 0 }), "once");
}
