//! The radio's index, every song of the library, is made once for all who ask at once: ten questions for similar albums made ten of
//! them, and the server's memory rose by 230 MB more in half a second (2026-12-24).

use std::sync::Arc;

use super::filter_builds_tests::fixture_app;
use cratarr_domain::serve::who::Acting;
use cratarr_playing::app::radio::ready;

/// Who asks while it is made waits for that one.
#[tokio::test]
async fn who_asks_at_once_gets_one_index() {
    let app = fixture_app("radio-one-index").await;
    let served = app.served.clone().unwrap();
    let asks = Vec::from_iter((0..8).map(|_| {
        let (served, app) = (served.clone(), app.clone());
        cratarr_core::run::spawn(async move { ready(&served.library, &served.catalogue, &served.userdata, Some(&app.crates), &Acting::Cratarr).await })
    }));
    let mut made = Vec::new();
    for ask in asks {
        made.push(ask.await.unwrap().unwrap().0);
    }
    assert!(made[0].songs.len() >= 2, "the fixture library's songs");
    let others = made.iter().filter(|index| !Arc::ptr_eq(index, &made[0])).count();
    assert_eq!(others, 0, "of eight who asked at once so many had another index made than the first");
}
