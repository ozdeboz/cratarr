//! The app made over its server as the start opens it (`main`: `Serve::open`, then `App::new`), nothing attached before.

use crate::app::App;

/// The start opens its server bare and makes the app over it, so whatever the app asks of the server while it is made is
/// attached by then (OWN-1 base tier rows 13/16: the outside services, made at the top). The other tests' servers have
/// their parts attached first (`serve::testing::attached`, a boot's fake), so only a bare one shows the order.
#[test]
fn an_app_is_made_over_a_server_as_the_start_opens_it() {
    let root = cratarr_catalogue::tags::fixtures::dir("start-bare-server");
    let (music, data) = (root.join("music"), root.join("data"));
    std::fs::create_dir_all(music.join(cratarr_playlists::playlists::PLAYLIST_DIR)).unwrap();
    std::fs::create_dir_all(&data).unwrap();
    cratarr_base::folders::add_test_root(&root);
    // Made on a thread of its own, as the start makes it on its runtime: a panic while it is made is the thread's answer.
    let made = std::thread::spawn(move || {
        let dir = data.to_string_lossy().into_owned();
        let env = |k: &str| (k == "CRATARR_DATA_DIR").then(|| dir.clone());
        let cfg = cratarr_core::config::Config::from_lookup(env).unwrap();
        let saved = cratarr_store::settings::Saved { music_folder: Some(music.to_string_lossy().into_owned()), ..Default::default() };
        let served = cratarr_served::serve::Serve::open(Some(&data), &env).unwrap();
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        rt.block_on(async move {
            let catalogue = served.catalogue().clone();
            App::new(cfg, saved, cratarr_store::settings::Origin::Env, Some(served), catalogue, cratarr_store::userdata::open_steps::testing::for_tests()).await.map(|_| ())
        })
    })
    .join();
    let said = match &made {
        Ok(Ok(())) => String::new(),
        Ok(Err(e)) => format!("{e:#}"),
        Err(panic) => panic.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| panic.downcast_ref::<String>().cloned()).unwrap_or_default(),
    };
    assert!(matches!(made, Ok(Ok(()))), "the app is made over a bare server: {said}");
    std::fs::remove_dir_all(&root).ok();
}
