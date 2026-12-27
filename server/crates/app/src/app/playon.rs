//! Play On (decision 0031): the players Cratarr commands, and what each plays.
//!
//! A player is the Android app (android/). It keeps `GET /api/players/{name}/connect` open (server-sent events: the
//! commands for it) and reports what it plays with `PUT /api/players/{name}/state`. Home Assistant, or anything else,
//! reads `GET /api/players`, commands a player with `POST /api/players/{name}/command`, and is told of every change:
//! the player list is POSTed to each webhook (`GET`/`PUT /api/players/settings`, kept in `players.json`).
//!
//! Players live in memory: one whose connection is closed is offline; one not heard of since the start is unknown.

#[cfg(test)]
use cratarr_domain::ids::AccountId;
#[cfg(test)]
use std::collections::HashMap;
#[cfg(any(test, feature = "test-utils"))]
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(any(test, feature = "test-utils"))]
use std::sync::Arc;
#[cfg(test)]
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(test)]
use anyhow::Result;
#[cfg(test)]
use cratarr_base::app::queue_base::PlayedOn;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_playlists::app::playlists::PlaylistService;
#[cfg(test)]
use cratarr_core::app::error::ToggleError;
#[cfg(test)]
use cratarr_base::{app::playon_base::PlayerView, app::playon_base::QueueItem};
#[cfg(any(test, feature = "test-utils"))]
use cratarr_playing::app::playon::PlayOn;

/// Play On over an empty library, with no files kept (other modules' tests).
#[cfg(any(test, feature = "test-utils"))]
pub async fn for_tests() -> Arc<PlayOn> {
    testing::play_on().await
}

/// Test helpers, for this module's tests and those of the crates above (`PlayOn::for_tests`, SPLIT-PLAN 3.2).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;
    use cratarr_playing::app::playon::PlayOn;

    /// Play On over an empty library, with no files kept.
    pub async fn play_on() -> Arc<PlayOn> {
        static N: AtomicU64 = AtomicU64::new(0);
        let d = std::env::temp_dir().join(format!("cratarr-playon-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir_all(d.join(cratarr_playlists::playlists::PLAYLIST_DIR)).unwrap();
        // Cratarr's own server, as `App::new` and `main` wire it (G3: who administers and whose players are its word): no account, so
        // signing in is off; the library on its user data and its catalogue.
        let served = cratarr_served::serve::Serve::open(None, &|_| None).unwrap();
        let lib = cratarr_base::app::library::Library::new(None, Some(d.to_string_lossy().into_owned()), Vec::new(), Default::default(), None, served.userdata.clone(), Some(served.library.clone()), served.catalogue().clone(), || Ok(false), cratarr_base::source::none_of_its_own()).await.unwrap();
        let journal = Arc::new(cratarr_store::journal::Journal::open(None).unwrap());
        let state = cratarr_playlists::sync_state::SyncState::open(None).unwrap();
        let sync = Arc::new(cratarr_playlists::app::sync::SyncService::new(lib.clone(), cratarr_playlists::app::playlists::testing::stores_for_tests(&lib, Some(served.accounts.users.clone())).await, state, journal.clone()));
        let accounts = served.accounts.clone();
        PlayOn::new(lib.clone(), Arc::new(PlaylistService::new(lib, sync, journal, Some(crate::app::app_served::open_library(&served)))), Some(accounts), None)
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;
            use cratarr_base::{app::along_base::FollowTarget, app::playon_base::AnnounceState, app::playon_base::Announcing, app::playon_base::Command, app::playon_base::LinkView, app::playon_base::MovedTo, app::playon_base::Output, app::playon_base::PlayFrom, app::playon_base::QueueTrack, app::playon_base::ReportedLink, app::playon_base::Sleep};
    use cratarr_playing::app::playon::Commands;
    use cratarr_playing::app::playon::DeviceTrack;
    use cratarr_playing::app::playon::Entry;
    use cratarr_playing::app::playon::MAX_DELAY_MS;
    use cratarr_playing::app::playon::MOVED_SHOWN;
    use cratarr_playing::app::playon::OWN_MUSIC;
    use cratarr_playing::app::playon::PlayOn;
    use cratarr_playing::app::playon::PlayerKind;
    use cratarr_playing::app::playon::QUEUES;
    use cratarr_playing::app::playon::QUIET;
    use cratarr_playing::app::playon::Report;
    use cratarr_playing::app::playon::belongs_to;
    use cratarr_playing::app::playon::claim;
    use cratarr_playing::app::playon::generic_name;
    use cratarr_playing::app::playon::reach;

    #[tokio::test]
    async fn a_page_quiet_past_a_heartbeat_gives_its_name_to_the_next() {
        let p = play_on().await;
        let _page = p.connect_browser("Laptop", Some("tab-1"), &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert!(matches!(p.connect_browser("Laptop", Some("tab-2"), &cratarr_domain::serve::who::Acting::Cratarr), Err(ToggleError::Refused(_))), "still heard from");
        // The computer slept: the page before is quiet longer than its heartbeat.
        p.entries().get_mut("Laptop").unwrap().heard = Instant::now().checked_sub(QUIET + Duration::from_secs(1)).unwrap();
        let _woken = p.connect_browser("Laptop", Some("tab-2"), &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!(p.entries()["Laptop"].page.as_deref(), Some("tab-2"));
    }

    /// The commands a player was told since last asked.
    fn told(c: &mut Commands) -> Vec<serde_json::Value> {
        std::iter::from_fn(|| c.rx.try_recv().ok()).map(|m| serde_json::from_str(&m).unwrap()).collect()
    }

    fn said(c: &mut Commands) -> Vec<String> {
        told(c).iter().map(|m| m["command"].as_str().unwrap().to_string()).collect()
    }

    fn group_of(c: &mut Commands) -> Vec<Option<String>> {
        told(c).iter().filter(|m| m["command"] == "group").map(|m| m["leader"].as_str().map(str::to_string)).collect()
    }

    /// The commands a player got up to now, waiting a little for the first (a command sent from a task running beside the test).
    async fn told_soon(c: &mut Commands) -> Vec<serde_json::Value> {
        for _ in 0..50 {
            let got = told(c);
            if !got.is_empty() {
                return got;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        Vec::new()
    }

    /// TYPED-CONTRACT-CLIENTS B-M7 (red first): a measure asks only the players that sync play (the app); a page in a browser,
    /// which never plays in a group (decision 0033), is not asked, so the measure answers as soon as the app has, not after the wait.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_measure_asks_only_the_players_that_sync_play() {
        let cratarr = cratarr_domain::serve::who::Acting::Cratarr;
        let p = play_on().await;
        let (mut tablet, mut page) = (p.connect("tablet", &cratarr).unwrap(), p.connect_browser("Laptop", Some("tab-1"), &cratarr).unwrap());
        let _ = (told(&mut tablet), told(&mut page));
        let started = std::time::Instant::now();
        let measuring = {
            let p = p.clone();
            tokio::spawn(async move { p.measure(&cratarr_domain::serve::who::Acting::Cratarr).await })
        };
        let asked = told_soon(&mut tablet).await;
        let sample = asked.iter().find(|m| m["command"] == "sample").expect("the app is asked");
        let id = sample["id"].as_u64().unwrap();
        let heard = cratarr_playing::app::together::Sample { id, track: Some("cratarr/tr-1".into()), playing: true, position_ms: 1000.0, at_ms: 5000.0, ..Default::default() };
        p.sample("tablet", heard, &cratarr).unwrap();
        let measure = measuring.await.unwrap();
        assert!(started.elapsed() < std::time::Duration::from_millis(1200), "answered once the app had, not after the wait: {:?}", started.elapsed());
        assert!(!said(&mut page).iter().any(|c| c == "sample"), "the page is not asked");
        assert_eq!(measure.players.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["tablet"]);
        assert!(measure.silent.is_empty(), "none asked in vain: {:?}", measure.silent);
    }

    #[tokio::test]
    async fn anothers_shared_device_is_used_from_home_only() {
        use cratarr_domain::{serve::who::Scope, serve::who::Who};
        let mut tablet = Entry::new();
        (tablet.owner, tablet.shared) = (Some("ann".into()), true);
        let mut phone = Entry::new();
        phone.owner = Some("ann".into());
        assert!(reach(&tablet, "bob", None, false).is_ok(), "another user at home");
        assert!(matches!(reach(&tablet, "bob", None, true), Err(ToggleError::Fenced)), "another user away");
        assert!(reach(&tablet, "ann", None, true).is_ok(), "its owner from anywhere");
        assert!(matches!(reach(&phone, "bob", None, false), Err(ToggleError::Refused(_))), "not shared: none of theirs");

        let p = play_on().await;
        let _t = p.connect("Tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let _p = p.connect("Phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.entries().get_mut("Tablet").unwrap().owner = Some("ann".into());
        p.entries().get_mut("Tablet").unwrap().shared = true;
        p.entries().get_mut("Phone").unwrap().owner = Some("bob".into());
        let listed = |user: &str, home: bool| {
            let who = Who { user: user.into(), admin: false, scope: Scope::Full, home };
            let p = p.clone();
            let user = user.to_string();
            async move { p.list_for(Some(&user), &cratarr_domain::serve::who::Acting::of(&who)).into_iter().map(|v| v.name).collect::<Vec<_>>() }
        };
        assert_eq!(listed("bob", true).await, ["Phone", "Tablet"]);
        assert_eq!(listed("bob", false).await, ["Phone"], "away, another's shared device is left out");
        assert_eq!(listed("ann", false).await, ["Tablet"], "one's own from anywhere");
    }

    /// O2: announcing is for administrators and Home Assistant's key (an administrator's that controls), and of an http(s) clip
    /// only: any other account may not, not even on its own player, and no one sends a file's address.
    #[tokio::test]
    async fn a_user_may_not_announce() {
        use cratarr_domain::{serve::who::Scope, serve::who::Who};
        let p = play_on().await;
        let mut tablet = p.connect("Tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let _phone = p.connect("Phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.entries().get_mut("Tablet").unwrap().owner = Some("me".into());
        p.entries().get_mut("Phone").unwrap().owner = Some("bob".into());
        said(&mut tablet);
        let clip = |url: &str| Command::Announce { url: url.into(), id: "ha-1".into() };
        let who = |user: &str, admin: bool, scope: Scope| Who { user: user.into(), admin, scope, home: true };
        for scope in [Scope::Full, Scope::Control] {
            let r = p.command("Phone", clip("http://ha/tts.mp3"), &cratarr_domain::serve::who::Acting::of(&who("bob", false, scope))).await;
            assert!(matches!(r, Err(ToggleError::Forbidden(_))), "{scope:?}: {r:?}");
        }
        p.command("Tablet", clip("http://ha/tts.mp3"), &cratarr_domain::serve::who::Acting::of(&who("me", true, Scope::Control))).await.unwrap();
        assert_eq!(said(&mut tablet), vec!["announce"], "Home Assistant's key");
        let r = p.command("Tablet", clip("file:///sdcard/Music/a.mp3"), &cratarr_domain::serve::who::Acting::of(&who("me", true, Scope::Full))).await;
        assert!(matches!(r, Err(ToggleError::Refused(_))), "{r:?}");
        let r = p.command("Tablet", clip("http://ha/tts.mp3"), &cratarr_domain::serve::who::Acting::of(&who("me", true, Scope::Read))).await;
        assert!(r.is_err(), "a key that only reads");
    }

    #[tokio::test]
    async fn a_player_is_its_accounts_and_one_from_before_the_first_administrators() {
        // A name is one account's player (decision 0051).
        let mut entries = HashMap::new();
        claim(&mut entries, "Phone", Some("ann"), None).unwrap();
        assert_eq!(entries["Phone"].owner.as_deref(), Some("ann"));
        assert!(claim(&mut entries, "Phone", Some("bob"), None).is_err(), "a name is one player's");
        claim(&mut entries, "Phone", None, None).unwrap();
        assert_eq!(entries["Phone"].owner.as_deref(), Some("ann"), "Cratarr's own work makes no one its owner");
        let old = Entry::new();
        assert!(belongs_to(&old, "me", Some("me")) && !belongs_to(&old, "bob", Some("me")), "from before accounts: the first administrator's");

        let p = play_on().await;
        let _phone = p.connect("Phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let tablet = p.connect("Tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.entries().get_mut("Phone").unwrap().owner = Some("ann".into());
        p.entries().get_mut("Tablet").unwrap().owner = Some("bob".into());
        let names = |user: Option<&str>| p.list_for(user, &cratarr_domain::serve::who::Acting::Cratarr).into_iter().map(|v| v.name).collect::<Vec<_>>();
        assert_eq!(names(Some("ann")), ["Phone"]);
        assert_eq!(names(Some("bob")), ["Tablet"]);
        assert_eq!(names(None), ["Phone", "Tablet"]);
        // One's own devices, removed: not while connected, nor another's.
        assert!(p.forget("Tablet", "bob").is_err(), "connected");
        drop(tablet);
        assert!(!p.forget("Tablet", "ann").unwrap(), "not hers");
        assert!(p.forget("Tablet", "bob").unwrap());
        assert_eq!(names(None), ["Phone"]);

        // Shared with everyone (0.9.8): bob sees ann's Phone, marked hers; he still cannot remove it.
        p.entries().get_mut("Phone").unwrap().shared = true;
        let seen = p.list_for(Some("bob"), &cratarr_domain::serve::who::Acting::Cratarr);
        assert_eq!(seen.iter().map(|v| (v.name.as_str(), v.mine, v.shared, v.owner.as_deref())).collect::<Vec<_>>(), [("Phone", false, true, Some("ann"))]);
        assert!(p.list_for(Some("ann"), &cratarr_domain::serve::who::Acting::Cratarr)[0].mine);
        assert!(!p.forget("Phone", "bob").unwrap(), "removing stays hers");
    }

    #[tokio::test]
    async fn a_group_is_heard_through_one_s_own_player_in_it_and_no_other_way() {
        let p = play_on().await;
        p.serve_sync_play(1704, 1000, None);
        let (_tablet, _page, _his) = (p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap(), p.connect_browser("page", Some("tab-1"), &cratarr_domain::serve::who::Acting::Cratarr).unwrap(), p.connect("his", &cratarr_domain::serve::who::Acting::Cratarr).unwrap());
        p.own("tablet", "ann");
        p.own("page", "ann");
        p.own("his", "bob");
        p.command("page", Command::Join { to: "tablet".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let hears = |user: &str, leader: &str, player: &str| p.heard_by(Some(user), false, leader, player);
        assert!(hears("ann", "tablet", "page"));
        assert!(hears("ann", "tablet", "tablet"), "the leader is in its own group");
        assert!(!hears("bob", "tablet", "page"), "another account's player in the group");
        assert!(!hears("bob", "tablet", "his"), "his own player, not in the group");
        assert!(!hears("ann", "tablet", "made up"), "no such player");
        assert!(!hears("ann", "made up", "page"), "no such group");
        assert!(!hears("ann", "page", "page"), "a follower leads nothing");
        // A Kodi's signed link is no one's: it goes by the group alone.
        assert!(p.heard_by(None, false, "tablet", "page"));
        assert!(!p.heard_by(None, false, "tablet", "his"));
        // Shared with everyone, a player is theirs to use at home, and so is what it hears.
        p.entries().get_mut("page").unwrap().shared = true;
        assert!(hears("bob", "tablet", "page"));
        assert!(!p.heard_by(Some("bob"), true, "tablet", "page"), "away from home");
    }

    #[tokio::test]
    async fn a_browser_is_a_player_while_open_and_follows_a_group_but_never_leads_one() {
        let p = play_on().await;
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() };
        p.serve_sync_play(1704, 1000, None);
        let mut page = p.connect_browser("Chrome on Android", Some("tab-1"), &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let _tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!(p.get("Chrome on Android", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().kind, "browser");
        // Commands reach it as they reach the app.
        p.command("Chrome on Android", Command::play(vec![t("tr-1"), t("tr-2")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(said(&mut page).contains(&"play".to_string()));
        p.report("Chrome on Android", Report { index: 1, playing: true, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        // A page follows a group as a Kodi does (its sound as one stream), and none follows it.
        said(&mut page);
        p.command("Chrome on Android", Command::Join { to: "tablet".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(group_of(&mut page), vec![Some("tablet".to_string())]);
        p.command("Chrome on Android", Command::Leave, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(group_of(&mut page), vec![None]);
        assert!(matches!(p.command("tablet", Command::Join { to: "Chrome on Android".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await, Err(ToggleError::Refused(_))));
        // The page reloaded: it comes back without a queue and gets Cratarr's back.
        drop(page);
        let mut again = p.connect_browser("Chrome on Android", Some("tab-1"), &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        // Another tab may not take that name while this one holds it, nor a name the app holds.
        assert!(matches!(p.connect_browser("Chrome on Android", Some("tab-2"), &cratarr_domain::serve::who::Acting::Cratarr), Err(ToggleError::Refused(_))));
        assert!(matches!(p.connect_browser("tablet", Some("tab-2"), &cratarr_domain::serve::who::Acting::Cratarr), Err(ToggleError::Refused(_))));
        said(&mut again);
        p.report("Chrome on Android", Report { index: -1, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let back = told(&mut again);
        let play = back.iter().find(|m| m["command"] == "play").expect("its queue given back");
        assert_eq!((play["tracks"].as_array().unwrap().len(), play["index"].as_u64()), (2, Some(1)));
    }

    #[tokio::test]
    async fn a_player_gone_long_gets_its_queue_back_paused_and_one_just_gone_plays_on() {
        let p = play_on().await;
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() };
        let page = p.connect_browser("tablet", Some("tab-1"), &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.command("tablet", Command::play(vec![t("tr-1"), t("tr-2")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        p.report("tablet", Report { index: 0, playing: true, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        // Killed while it played (no pause reported), and back at once: it plays on (an update, a crash and restart).
        drop(page);
        let mut again = p.connect_browser("tablet", Some("tab-1"), &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        said(&mut again);
        p.report("tablet", Report { index: -1, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let play = told(&mut again).into_iter().find(|m| m["command"] == "play").expect("its queue given back");
        assert_eq!(play["paused"].as_bool(), None, "just gone: playing on");
        p.report("tablet", Report { index: 0, playing: true, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        // Killed while it played, and back only an hour later (the salon at night, 2026-11-04): paused, where it was.
        drop(again);
        p.entries().get_mut("tablet").unwrap().reported = SystemTime::now() - Duration::from_secs(3_600);
        let mut later = p.connect_browser("tablet", Some("tab-1"), &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        said(&mut later);
        p.report("tablet", Report { index: -1, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let play = told(&mut later).into_iter().find(|m| m["command"] == "play").expect("its queue given back");
        assert_eq!(play["paused"].as_bool(), Some(true), "gone long: paused");
    }

    #[tokio::test]
    async fn a_pause_while_away_gives_the_queue_back_paused() {
        let p = play_on().await;
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() };
        let page = p.connect_browser("Laptop", Some("tab-1"), &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.command("Laptop", Command::play(vec![t("tr-1"), t("tr-2")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        p.report("Laptop", Report { index: 0, playing: true, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        // The computer went away playing; Home Assistant paused it meanwhile.
        drop(page);
        assert!(matches!(p.command("Laptop", Command::Pause, &cratarr_domain::serve::who::Acting::Cratarr).await, Err(ToggleError::Refused(_))));
        let mut again = p.connect_browser("Laptop", Some("tab-1"), &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        said(&mut again);
        p.report("Laptop", Report { index: -1, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let back = told(&mut again);
        let play = back.iter().find(|m| m["command"] == "play").expect("its queue given back");
        assert_eq!(play["paused"].as_bool(), Some(true), "paused, as it was told while away");
    }

    #[tokio::test]
    async fn a_seek_by_moves_on_or_back_from_where_it_is() {
        let p = play_on().await;
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() };
        let mut tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.command("tablet", Command::play(vec![t("tr-1")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        said(&mut tablet);
        p.report("tablet", Report { index: 0, position_ms: 60_000, duration_ms: Some(200_000), playing: false, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let sought = |c: &mut Commands| told(c).iter().filter(|m| m["command"] == "seek").filter_map(|m| m["position_ms"].as_u64()).last();
        let by = |ms: i64| Command::Seek { position_ms: None, percent: None, by_ms: Some(ms), wind: false };
        p.command("tablet", by(10_000), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(sought(&mut tablet), Some(70_000), "on from where it is");
        p.command("tablet", by(-90_000), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(sought(&mut tablet), Some(0), "never before the start");
        p.command("tablet", by(500_000), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(sought(&mut tablet), Some(199_000), "short of the end by a second");
        // As the page sends it; the player is told a position only.
        let c: Command = serde_json::from_str(r#"{"command":"seek","by_ms":-30000}"#).unwrap();
        assert_eq!(c, by(-30_000));
    }

    /// Play from: a queue's tracks name the copy they are heard from, and that lasts as long as the queue. A player is told it,
    /// reports it with the rest and is given it back: a field `QueueTrack` lacks is lost at any of the three.
    #[tokio::test]
    async fn a_queue_keeps_the_copy_its_tracks_are_heard_from_through_a_report_and_back() {
        let p = play_on().await;
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() };
        let mut tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        said(&mut tablet);
        p.command("tablet", Command::play(vec![QueueTrack { from: Some("/media/incoming".into()), ..t("tr-1") }, t("tr-2")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let first = told(&mut tablet);
        let play = first.iter().find(|m| m["command"] == "play").expect("told to play");
        assert_eq!(play["tracks"][0]["from"], "/media/incoming");
        assert_eq!(play["tracks"][1].get("from"), None, "a track that names none");

        // As a player reports its queue, by what it was told.
        let queue: Vec<QueueTrack> = serde_json::from_value(play["tracks"].clone()).unwrap();
        let version = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_version;
        p.report("tablet", Report { index: 0, version: Some(version), queue: Some(queue), ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();

        // Its app is updated: back without a queue, it is given Cratarr's.
        drop(tablet);
        let mut tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        said(&mut tablet);
        p.report("tablet", Report { index: -1, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let back = told(&mut tablet);
        let play = back.iter().find(|m| m["command"] == "play").expect("its queue given back");
        assert_eq!(play["tracks"][0]["from"], "/media/incoming", "whole");
        assert_eq!(play["tracks"][1].get("from"), None);
    }

    #[tokio::test]
    async fn a_player_given_its_queue_back_is_not_emptied_by_what_it_said_before_it_had_it() {
        let p = play_on().await;
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() };
        let tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.command("tablet", Command::play(vec![t("tr-1"), t("tr-2"), t("tr-3")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let version = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_version;
        p.report("tablet", Report { index: 1, version: Some(version), ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();

        // Its app is updated: back without a queue, it is given Cratarr's, and reports once more before that reaches it.
        drop(tablet);
        let mut tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        said(&mut tablet);
        p.report("tablet", Report { index: -1, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let back = told(&mut tablet);
        let play = back.iter().find(|m| m["command"] == "play").expect("its queue given back");
        p.report("tablet", Report { index: -1, queue: Some(Vec::new()), ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let v = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!((v.queue_length, v.index), (3, 1), "not emptied, and still where it was");
        // Nor with the version its group came with as it connected (the tablet at 00:36, 2026-10-18): the queue given
        // back has a version of its own.
        assert!(play["version"].as_u64() > Some(version));
        p.report("tablet", Report { index: -1, queue: Some(Vec::new()), version: Some(version), ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let v = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!((v.queue_length, v.index), (3, 1), "not emptied by a report with the group's version");

        // Once it has it, its reports count again: the queue as it holds it, emptied too.
        p.report("tablet", Report { index: -1, queue: Some(Vec::new()), version: play["version"].as_u64(), ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!(p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_length, 0);
    }

    /// A player that plays on a track its queue let go of (the owner, 2026-12-26: an excluded track sounded under the next one's name):
    /// what is shown is what the player says it plays, never the track that stands at its number, and its queue is sent again, once a
    /// version. Only a report made after the player had the edit counts: one under way when the queue changed says what was, and the
    /// next track shows at once, as ever.
    #[tokio::test]
    async fn a_player_on_a_track_its_queue_let_go_of_is_shown_so_and_given_its_queue_again() {
        let acting = cratarr_domain::serve::who::Acting::Cratarr;
        let p = play_on().await;
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() };
        let mut laptop = p.connect_browser("Laptop", Some("tab-1"), &acting).unwrap();
        p.command("Laptop", Command::play(vec![t("tr-1"), t("tr-2"), t("tr-3")], 0, 0), &acting).await.unwrap();
        let play = told(&mut laptop).into_iter().find(|m| m["command"] == "play").expect("told to play");
        let entry = |i: usize| play["tracks"][i]["entry"].as_str().unwrap().to_string();
        let says = |i: usize, version: &serde_json::Value| {
            let r = Report { index: 1, entry: Some(entry(i)), version: version.as_u64(), position_ms: 5_000, playing: true, ..Report::default() };
            p.report("Laptop", r, &acting).unwrap();
            p.get("Laptop", &acting).unwrap()
        };
        assert_eq!(says(1, &play["version"]).title.as_deref(), Some("tr-2"));
        p.command("Laptop", Command::Remove { index: None, entry: Some(entry(1)), then: Default::default() }, &acting).await.unwrap();
        let removed = told(&mut laptop).into_iter().find(|m| m["command"] == "remove").expect("told the removal");

        // Under way when the queue changed: the next track is on its way, and nothing is sent.
        assert_eq!(says(1, &play["version"]).title.as_deref(), Some("tr-3"), "the next shows at once");
        assert_eq!(said(&mut laptop), Vec::<String>::new());

        // It had the edit and plays the track on: its queue again, from the track that came next.
        says(1, &removed["version"]);
        let again = told(&mut laptop);
        let given = again.iter().find(|m| m["command"] == "play").expect("its queue sent again");
        let ids: Vec<&str> = given["tracks"].as_array().unwrap().iter().filter_map(|t| t["id"].as_str()).collect();
        assert_eq!((ids, given["index"].as_u64(), given["paused"].as_bool()), (vec!["tr-1", "tr-3"], Some(1), None));
        assert!(given["version"].as_u64() > removed["version"].as_u64(), "a version of its own");
        // What it says from before that reached it is not judged.
        says(1, &removed["version"]);
        assert_eq!(said(&mut laptop), Vec::<String>::new(), "once a version");

        // One that cannot do it: shown as it says, and not sent its queue at every report.
        for _ in 0..3 {
            let v = says(1, &given["version"]);
            assert_eq!((v.title.as_deref(), v.playing, v.index), (Some("tr-2"), true, -1), "the track it plays, at no place of the queue");
        }
        assert_eq!(said(&mut laptop), Vec::<String>::new());
        // One that did.
        let v = says(2, &given["version"]);
        assert_eq!((v.title.as_deref(), v.index), (Some("tr-3"), 1));
    }

    /// The same where nothing comes after the track let go of: the queue ends there, paused at its last; none left, it stops.
    #[tokio::test]
    async fn a_player_on_the_last_track_its_queue_let_go_of_ends_there() {
        let acting = cratarr_domain::serve::who::Acting::Cratarr;
        for (before, command, index) in [(1, "play", Some(0)), (0, "stop", None)] {
            let p = play_on().await;
            let t = |i: usize| QueueTrack { source: "cratarr".into(), id: format!("tr-{i}"), name: format!("tr-{i}"), ..QueueTrack::default() };
            let mut laptop = p.connect_browser("Laptop", Some("tab-1"), &acting).unwrap();
            p.command("Laptop", Command::play((0..=before).map(t).collect(), 0, 0), &acting).await.unwrap();
            let play = told(&mut laptop).into_iter().find(|m| m["command"] == "play").expect("told to play");
            let entry = play["tracks"][before]["entry"].as_str().unwrap().to_string();
            p.command("Laptop", Command::Remove { index: None, entry: Some(entry.clone()), then: Default::default() }, &acting).await.unwrap();
            let removed = told(&mut laptop).into_iter().find(|m| m["command"] == "remove").expect("told the removal");
            let r = Report { index: before as i64, entry: Some(entry), version: removed["version"].as_u64(), playing: true, ..Report::default() };
            p.report("Laptop", r, &acting).unwrap();
            let again = told(&mut laptop);
            let given = again.iter().find(|m| m["command"] == command).unwrap_or_else(|| panic!("{command}: {again:?}"));
            assert_eq!((given["index"].as_u64(), given["paused"].as_bool()), (index, index.map(|_| true)), "{command}");
        }
    }

    #[tokio::test]
    async fn a_stopped_queue_is_kept_and_a_switch_takes_it_up_where_it_was() {
        let p = play_on().await;
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), album: Some("Transit".into()), ..QueueTrack::default() };
        let mut tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.command("tablet", Command::play(vec![t("tr-1"), t("tr-2"), t("tr-3")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let first = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queues.unwrap();
        assert_eq!((first.len(), first[0].name.as_str(), first[0].playing, first[0].from.as_deref()), (1, "Transit", true, Some("tracks")));
        let version = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_version;
        let reported = std::time::Instant::now();
        p.report("tablet", Report { index: 1, version: Some(version), position_ms: 40_000, playing: true, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();

        // Stopped, then something new, by name: the one before is kept whole, where it stood. (A Play while it plays goes into
        // it: decision 0033, amended.)
        p.command("tablet", Command::Stop { moved_to: None, kept: false }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let mut chill = Command::play(vec![t("tr-7")], 0, 0);
        if let Command::Play { from, .. } = &mut chill {
            from.name = Some("Chill".into());
        }
        p.command("tablet", chill, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let list = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queues.unwrap();
        assert_eq!(list.iter().map(|q| (q.name.as_str(), q.playing, q.tracks)).collect::<Vec<_>>(), vec![("Chill", true, 1), ("Transit", false, 3)]);
        let told_play = told(&mut tablet).into_iter().rfind(|m| m["command"] == "play").unwrap();
        assert_eq!(told_play["queue_name"], "Chill", "the player is told the queue's name and id");
        assert_eq!(told_play["queue_id"].as_str(), Some(list[0].id.as_str()));

        // Taken up again: from its track and position, playing as it played; Chill kept in its place.
        let transit = list[1].id.clone();
        p.command("tablet", Command::Queue { id: transit.clone(), played_on: None }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let play = told(&mut tablet).into_iter().find(|m| m["command"] == "play").unwrap();
        // A playing queue's position moves with time until it is left (`position_now`): from where it was told, no further than the
        // time since (real time, which the runtime's pause does not hold; G2.4 gives Play On its runtime's clock).
        assert_eq!((play["index"].as_u64(), play["paused"].as_bool()), (Some(1), None));
        let position = play["position_ms"].as_u64().unwrap();
        assert!((40_000..=40_000 + reported.elapsed().as_millis() as u64).contains(&position), "{position}");
        assert_eq!(play["tracks"].as_array().map(Vec::len), Some(3), "whole, nothing of Chill's brought along");
        let list = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queues.unwrap();
        assert_eq!(list.iter().map(|q| (q.name.as_str(), q.playing)).collect::<Vec<_>>(), vec![("Transit", true), ("Chill", false)]);
        assert_eq!(list[0].id, transit);

        // Renamed (the playing one too) and deleted (not the playing one).
        p.command("tablet", Command::QueueRename { id: list[1].id.clone(), name: "  Evening  ".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(matches!(p.command("tablet", Command::QueueDelete { id: transit }, &cratarr_domain::serve::who::Acting::Cratarr).await, Err(ToggleError::Refused(_))));
        let evening = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queues.unwrap()[1].clone();
        assert_eq!(evening.name, "Evening");
        p.command("tablet", Command::QueueDelete { id: evening.id }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queues.unwrap().len(), 1);
        // A stop keeps it too.
        p.command("tablet", Command::Stop { moved_to: None, kept: false }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let list = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queues.unwrap();
        assert_eq!(list.iter().map(|q| (q.name.as_str(), q.playing)).collect::<Vec<_>>(), vec![("Transit", false)]);
    }

    /// A tablet playing album A (a1 to a4) from a1, with p added by Play next and q by Add to queue; its connection cleared
    /// of what it was told, and the queues it lists.
    async fn album_with_added(p: &Arc<PlayOn>) -> (Commands, Vec<QueueItem>) {
        let t = |id: &str, album: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), album: Some(album.into()), ..QueueTrack::default() };
        let mut tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let a: Vec<QueueTrack> = ["a1", "a2", "a3", "a4"].into_iter().map(|id| t(id, "A")).collect();
        p.command("tablet", Command::play(a, 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        playing_at(p, 0);
        let add = |id: &str, how: &str| Command::Add { from: PlayFrom::default(), tracks: vec![t(id, "X")], at: None, after: None, how: Some(how.into()), now: false };
        p.command("tablet", add("p", "next"), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        p.command("tablet", add("q", "last"), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let before = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queues.unwrap();
        said(&mut tablet);
        (tablet, before)
    }

    /// Album B's three tracks, played: as a Play button asks.
    fn album_b(clear: bool) -> Command {
        let b = ["b1", "b2", "b3"].into_iter().map(|id| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), album: Some("B".into()), ..QueueTrack::default() });
        let mut play = Command::play(b.collect(), 0, 0);
        if let Command::Play { from, .. } = &mut play {
            from.clear = clear;
        }
        play
    }

    #[tokio::test]
    async fn an_album_played_replaces_the_queue_and_keeps_what_was_added_by_hand() {
        // A Play replaces the queue (decision 0033, amended 2026-12-14; SCENARIOS-PB PB.1): B is the queue, b1 starting, a
        // new queue named after B; A is left behind as it stood. Asked where no sheet can show, the tracks added by hand
        // still to come are kept, each in its place (PB.8's Keep, PB.10): p right after b1, q after B.
        let p = play_on().await;
        let (mut tablet, before) = album_with_added(&p).await;
        p.command("tablet", album_b(false), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let play = told(&mut tablet).into_iter().rfind(|m| m["command"] == "play").expect("the player told the queue");
        let ids: Vec<&str> = play["tracks"].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["b1", "p", "b2", "b3", "q"]);
        assert_eq!(play["index"].as_u64(), Some(0), "B starts");
        let lanes: Vec<Option<&str>> = play["tracks"].as_array().unwrap().iter().map(|t| t["lane"].as_str()).collect();
        assert_eq!(lanes, [None, Some("next"), None, None, Some("last")], "p and q still added by hand, each in its lane");
        let after = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queues.unwrap();
        assert_eq!(after.len(), before.len() + 1, "A left behind");
        assert_ne!(after[0].id, before[0].id, "a new queue");
        assert_eq!(after[0].name, "B");
        assert_eq!(after[1].id, before[0].id, "A, as it stood");
    }

    #[tokio::test]
    async fn an_album_played_with_clear_leaves_what_was_added_by_hand_out() {
        // The sheet's Clear (SCENARIOS-PB PB.8): B's tracks alone.
        let p = play_on().await;
        let (mut tablet, _) = album_with_added(&p).await;
        p.command("tablet", album_b(true), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let play = told(&mut tablet).into_iter().rfind(|m| m["command"] == "play").expect("the player told the queue");
        let ids: Vec<&str> = play["tracks"].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["b1", "b2", "b3"]);
    }

    /// A tablet playing `ids` from the first (its report in), and its connection, cleared of what it was told.
    async fn playing_on_the_tablet(p: &Arc<PlayOn>, ids: &[&str]) -> Commands {
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() };
        let mut tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.command("tablet", Command::play(ids.iter().map(|id| t(id)).collect(), 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        playing_at(p, 0);
        said(&mut tablet);
        tablet
    }

    /// The tablet's report: it plays the track at `index`.
    fn playing_at(p: &Arc<PlayOn>, index: i64) {
        let version = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_version;
        p.report("tablet", Report { index, version: Some(version), playing: true, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
    }

    /// OWN-1 base tier, rows 1 and 2: the work below Play On hears its queues as a watch. The tablet set playing is told, its queue
    /// from its playing place and its owner as `owner_of` says.
    #[tokio::test]
    async fn the_queues_are_told_as_a_watch() {
        let p = play_on().await;
        let mut queues = p.queues();
        let _tablet = playing_on_the_tablet(&p, &["a", "b", "c"]).await;
        let told = tokio::time::timeout(Duration::from_secs(2), queues.wait_for(|q| !q.playing.is_empty())).await.ok().and_then(Result::ok).map(|q| q.clone()).unwrap_or_default();
        let tracks = ["a", "b", "c"].map(|id| ("cratarr".to_string(), id.to_string())).to_vec();
        assert_eq!(told.playing, vec![cratarr_base::app::playon_base::QueueAhead { owner: p.owner_of("tablet"), index: 0, tracks }]);
        assert!(told.owners.contains_key("tablet") || p.owner_of("tablet") == told.first_owner, "its owner told");
    }

    fn queued(p: &Arc<PlayOn>) -> Vec<String> {
        p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue.unwrap_or_default().into_iter().map(|t| t.id).collect()
    }

    fn entries(p: &Arc<PlayOn>) -> Vec<String> {
        p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue.unwrap_or_default().into_iter().map(|t| t.entry).collect()
    }

    #[tokio::test]
    async fn a_play_from_a_later_track_leaves_the_tracks_before_it_out() {
        // The history holds only what played (decision 0033, amended; SCENARIOS-HP HP1): an album played from its fourth
        // track goes in from there on, nothing queued or something playing alike.
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() };
        let album = || ["t1", "t2", "t3", "t4", "t5", "t6"].into_iter().map(t).collect::<Vec<_>>();
        let p = play_on().await;
        let mut tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.command("tablet", Command::play(album(), 3, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let play = told(&mut tablet).into_iter().rfind(|m| m["command"] == "play").unwrap();
        assert_eq!(play["index"].as_u64(), Some(0), "nothing queued: it plays first");
        assert_eq!(queued(&p), ["t4", "t5", "t6"]);
        // Over a queue that plays: it replaces it (SCENARIOS-PB PB.7), from t4 on.
        let p = play_on().await;
        let mut tablet = playing_on_the_tablet(&p, &["p", "q"]).await;
        p.command("tablet", Command::play(album(), 3, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let play = told(&mut tablet).into_iter().rfind(|m| m["command"] == "play").unwrap();
        assert_eq!(play["index"].as_u64(), Some(0));
        assert_eq!(queued(&p), ["t4", "t5", "t6"]);
    }

    #[tokio::test]
    async fn a_tap_on_a_later_track_plays_it_now_and_keeps_the_ones_passed() {
        // SCENARIOS-HP HP2: w4 tapped while w1 plays is moved right after it and played; w2 and w3 stay to come, in order.
        // The player is told the move and the jump, each by entry, as it applies them now.
        let p = play_on().await;
        let mut tablet = playing_on_the_tablet(&p, &["w1", "w2", "w3", "w4", "w5"]).await;
        let w4 = entries(&p)[3].clone();
        p.command("tablet", Command::Jump { index: None, entry: Some(w4.clone()) }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(queued(&p), ["w1", "w4", "w2", "w3", "w5"]);
        let heard = told(&mut tablet);
        let names: Vec<&str> = heard.iter().filter_map(|m| m["command"].as_str()).collect();
        assert_eq!(names, ["move", "jump"]);
        assert_eq!((heard[0]["entry"].as_str(), heard[1]["entry"].as_str(), heard[1]["index"].as_u64()), (Some(w4.as_str()), Some(w4.as_str()), Some(1)));
        // The next one: where it is, nothing moved.
        playing_at(&p, 1);
        let w2 = entries(&p)[2].clone();
        p.command("tablet", Command::Jump { index: None, entry: Some(w2) }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(queued(&p), ["w1", "w4", "w2", "w3", "w5"]);
        let names: Vec<String> = told(&mut tablet).iter().filter_map(|m| m["command"].as_str().map(str::to_string)).collect();
        assert_eq!(names, ["jump"]);
    }

    #[tokio::test]
    async fn a_tap_on_a_played_track_plays_it_again_as_a_new_entry_and_the_past_stays() {
        // SCENARIOS-PB PB.14 (the owner, 2026-12-18: the past only grows): w1 tapped in the queue while w3 plays goes in again
        // right after w3, a new entry, and plays now; w1 and w2 stay as they played. Back is Previous, not a jump.
        let p = play_on().await;
        let mut tablet = playing_on_the_tablet(&p, &["w1", "w2", "w3", "w4"]).await;
        playing_at(&p, 2);
        let (w1, w3) = (entries(&p)[0].clone(), entries(&p)[2].clone());
        p.command("tablet", Command::Jump { index: None, entry: Some(w1.clone()) }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(queued(&p), ["w1", "w2", "w3", "w1", "w4"]);
        let now = entries(&p);
        assert_eq!(now[0], w1, "the played one stays where it played");
        assert_ne!(now[3], w1, "a new entry");
        let heard = told(&mut tablet);
        let add = heard.iter().find(|m| m["command"] == "add").expect("told as an add");
        assert_eq!((add["after"].as_str(), add["now"].as_bool()), (Some(w3.as_str()), Some(true)));
        assert!(heard.iter().all(|m| m["command"] != "jump"), "no jump into the past");
        // A queue that ended keeps its past: the tapped one goes in after its last.
        playing_at(&p, 5);
        let w4 = entries(&p)[4].clone();
        p.command("tablet", Command::Jump { index: Some(1), entry: None }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(queued(&p), ["w1", "w2", "w3", "w1", "w4", "w2"]);
        let add = told(&mut tablet).into_iter().find(|m| m["command"] == "add").expect("told as an add");
        assert_eq!(add["after"].as_str(), Some(w4.as_str()));
    }

    #[tokio::test]
    async fn a_move_into_the_history_goes_next_and_a_played_track_does_not_move() {
        // SCENARIOS-HP HP4: what is to come moved into the history (Home Assistant's or the queue sheet's "to the top")
        // goes to the first place to come; a played track is refused, as the page's own move does.
        let p = play_on().await;
        let _tablet = playing_on_the_tablet(&p, &["w1", "w2", "w3", "w4"]).await;
        playing_at(&p, 1);
        let e = entries(&p);
        let moved = |entry: &str, after: &str| Command::Move { from: None, to: None, entry: Some(entry.into()), after: Some(after.into()) };
        p.command("tablet", moved(&e[3], &e[0]), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(queued(&p), ["w1", "w2", "w4", "w3"], "after a played one: next");
        p.command("tablet", moved(&e[2], ""), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(queued(&p), ["w1", "w2", "w3", "w4"], "to the front: next");
        let refused = p.command("tablet", moved(&e[0], &e[3]), &cratarr_domain::serve::who::Acting::Cratarr).await;
        assert!(matches!(refused, Err(ToggleError::Refused(_))), "a played one");
        assert_eq!(queued(&p), ["w1", "w2", "w3", "w4"]);
    }

    #[tokio::test]
    async fn an_add_before_the_playing_track_goes_right_after_it() {
        // SCENARIOS-HP HP5: an add placed in the history (a page that read the queue before these played) goes at the first
        // place to come.
        let p = play_on().await;
        let _tablet = playing_on_the_tablet(&p, &["w1", "w2", "w3"]).await;
        playing_at(&p, 2);
        let w1 = entries(&p)[0].clone();
        let x = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), ..QueueTrack::default() };
        let add = |id: &str, at: Option<usize>, after: Option<String>| Command::Add { from: PlayFrom::default(), tracks: vec![x(id)], at, after, how: None, now: false };
        p.command("tablet", add("x", None, Some(w1)), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        p.command("tablet", add("y", Some(0), None), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(queued(&p), ["w1", "w2", "w3", "y", "x"]);
    }

    #[tokio::test]
    async fn twenty_queues_a_player_the_oldest_not_renamed_going_first() {
        let p = play_on().await;
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() };
        let mut tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        // A Play while one plays goes into it (decision 0033, amended): each is left by a stop.
        let stop = || Command::Stop { moved_to: None, kept: false };
        p.command("tablet", Command::play(vec![t("first")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        p.command("tablet", stop(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        p.command("tablet", Command::play(vec![t("second")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let first = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queues.unwrap()[1].id.clone();
        p.command("tablet", Command::QueueRename { id: first, name: "Keep".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        for i in 0..30 {
            p.command("tablet", stop(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
            p.command("tablet", Command::play(vec![t(&format!("tr-{i}"))], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
            said(&mut tablet);
        }
        let list = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queues.unwrap();
        assert_eq!(list.len(), QUEUES);
        assert_eq!(list[0].name, "tr-29");
        assert!(list.iter().any(|q| q.name == "Keep"), "a renamed one stays");
        assert!(!list.iter().any(|q| q.name == "second"), "the oldest not renamed went");
    }

    #[tokio::test]
    async fn a_queue_the_player_starts_itself_or_empties_keeps_the_one_before() {
        let p = play_on().await;
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), artist: Some("Skalpel".into()), ..QueueTrack::default() };
        let _tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.command("tablet", Command::play(vec![t("tr-1"), t("tr-2")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let version = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_version;
        p.report("tablet", Report { index: 0, version: Some(version), ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();

        // Its own, named: the page in the app played an album there.
        let own = vec![QueueTrack { entry: "e-9".into(), ..t("tr-9") }];
        let named = Report { index: 0, version: Some(version), queue: Some(own), queue_id: Some("q-own".into()), queue_name: Some("Sleep".into()), ..Report::default() };
        p.report("tablet", named, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let list = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queues.unwrap();
        assert_eq!(list.iter().map(|q| (q.id.as_str(), q.name.as_str(), q.playing)).collect::<Vec<_>>()[0], ("q-own", "Sleep", true));
        assert_eq!((list[1].name.as_str(), list[1].tracks), ("Skalpel", 2), "the one before, named after its artist");
        // Emptied there (an app from before names none): kept too, and nothing plays.
        p.report("tablet", Report { index: -1, version: Some(version), queue: Some(Vec::new()), ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let list = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queues.unwrap();
        assert_eq!(list.iter().map(|q| (q.name.as_str(), q.playing)).collect::<Vec<_>>(), vec![("Sleep", false), ("Skalpel", false)]);
    }

    #[tokio::test]
    async fn a_handover_moves_the_queue_as_itself_and_the_player_it_left_keeps_it() {
        let p = play_on().await;
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() };
        let (_phone, mut tablet) = (p.connect("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap(), p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap());
        let mut car = Command::play(vec![t("tr-1"), t("tr-2")], 0, 0);
        if let Command::Play { from, .. } = &mut car {
            from.name = Some("Car".into());
        }
        p.command("phone", car, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let id = p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queues.unwrap()[0].id.clone();
        p.command("phone", Command::Handover { to: "tablet".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let play = told(&mut tablet).into_iter().find(|m| m["command"] == "play").unwrap();
        assert_eq!((play["queue_id"].as_str(), play["queue_name"].as_str()), (Some(id.as_str()), Some("Car")));
        let phone = p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queues.unwrap();
        assert_eq!(phone.iter().map(|q| (q.id.as_str(), q.playing)).collect::<Vec<_>>(), vec![(id.as_str(), false)]);
        // A browser's are kept here too (0.12), so a device driving it can switch back.
        let _page = p.connect_browser("Chrome on Android", Some("tab-1"), &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.command("Chrome on Android", Command::play(vec![t("tr-1")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        // Left by a stop: a Play while one plays goes into it (decision 0033, amended).
        p.command("Chrome on Android", Command::Stop { moved_to: None, kept: false }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        p.command("Chrome on Android", Command::play(vec![t("tr-2")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let page = p.get("Chrome on Android", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queues.unwrap();
        assert_eq!(page.iter().map(|q| q.playing).collect::<Vec<_>>(), vec![true, false], "the playing one and the one left");
    }

    #[tokio::test]
    async fn a_shuffle_and_a_clear_are_once_and_answer_with_their_undo() {
        let p = play_on().await;
        let t = |i: usize| QueueTrack { source: "cratarr".into(), id: format!("tr-{i}"), name: format!("t{i}"), ..QueueTrack::default() };
        let mut tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        // 600 given, Home Assistant's play with shuffle: 500 drawn, shuffled once, told with no shuffle state.
        let play = Command::Play {
            from: PlayFrom::default(),
            tracks: Some((0..600).map(t).collect()),
            index: 0,
            position_ms: 0,
            shuffle: true,
            paused: false,
            queue_id: None,
            queue_name: None,
        };
        p.command("tablet", play, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let sent = told(&mut tablet).pop().unwrap();
        assert_eq!((sent["command"].as_str(), sent["tracks"].as_array().map(Vec::len), sent.get("shuffle")), (Some("play"), Some(500), None));
        let v = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.report("tablet", Report { index: 0, version: Some(v.queue_version), playing: true, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let order = |p: &PlayOn| p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue.unwrap().iter().map(|t| t.entry.clone()).collect::<Vec<_>>();
        let before = order(&p);

        // Home Assistant's shuffle switch on: shuffled once; the view says off; the player is told the order, not a state.
        let undo = p.answer("tablet", serde_json::from_str(r#"{"command":"shuffle","on":true}"#).unwrap(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let Some(Command::Restore { tracks }) = undo.clone() else { panic!("{undo:?}") };
        assert_eq!(tracks.iter().map(|t| t.entry.clone()).collect::<Vec<_>>(), before[1..], "the order before, by entry");
        assert_ne!(order(&p), before);
        assert_eq!(order(&p)[0], before[0], "the playing track stays");
        assert!(!p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().shuffled, "no shuffle state");
        let sent = told(&mut tablet).pop().unwrap();
        assert_eq!((sent["command"].as_str(), sent["shuffled"].as_bool()), (Some("upcoming"), Some(false)));
        // Its Undo, sent back as it came: the order before.
        assert_eq!(p.answer("tablet", undo.unwrap(), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap(), None);
        assert_eq!(order(&p), before);

        // Clear: the playing track plays on; Undo puts the rest back.
        let undo = p.answer("tablet", Command::Clear { then: Default::default() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().unwrap();
        assert_eq!(order(&p), before[..1]);
        p.answer("tablet", undo, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(order(&p), before);
        // Nothing to clear: nothing to undo. (A queue of one, after a stop: a Play while one plays goes into it.)
        p.command("tablet", Command::Stop { moved_to: None, kept: false }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        p.command("tablet", Command::play(vec![t(1)], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(p.answer("tablet", Command::Clear { then: Default::default() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap(), None);
    }

    /// MORE-9: a clear or a removal that says `stop` turns off what would fill the queue again, the player told so before the edit;
    /// said nothing, as from before, repeat stays on. Red first: it stays on whatever is said.
    #[tokio::test]
    async fn a_clear_that_says_stop_turns_repeat_and_autoplay_off() {
        use cratarr_base::app::queue_base::{Repeat, Then};
        let cratarr = &cratarr_domain::serve::who::Acting::Cratarr;
        let auto = Command::Autoplay { mode: cratarr_domain::app::radio_base::AutoplayMode::Similar, albums: None, restart: None, seed: None, within: None };
        for (fills, off) in [(Command::Repeat { mode: Repeat::All }, "repeat"), (auto, "autoplay")] {
            let p = play_on().await;
            let mut tablet = p.connect("tablet", cratarr).unwrap();
            p.command("tablet", Command::play(["a", "b"].map(|id| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() }).to_vec(), 0, 0), cratarr).await.unwrap();
            p.command("tablet", fills, cratarr).await.unwrap();
            let on = |p: &PlayOn| {
                let v = p.get("tablet", cratarr).unwrap();
                v.repeat == Repeat::All || v.autoplay.is_some()
            };
            p.command("tablet", Command::Clear { then: Then::Go }, cratarr).await.unwrap();
            assert!(on(&p), "{off}: goes on");
            told(&mut tablet);
            p.command("tablet", Command::Clear { then: Then::Stop }, cratarr).await.unwrap();
            assert!(!on(&p), "{off}: stopped");
            let words: Vec<String> = told(&mut tablet).iter().filter_map(|c| c["command"].as_str().map(str::to_string)).collect();
            assert_eq!(words, [off, "upcoming"], "told in turn");
        }
    }

    #[tokio::test]
    async fn bandcamp_previews_are_played_and_added_as_any_track_with_their_own_names() {
        let p = play_on().await;
        let mut tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        // A Bandcamp album as its page was read a moment ago: nothing is asked of Bandcamp here.
        let page = "https://playon.bandcamp.com/album/fake";
        let track = |n: u32, title: &str| cratarr_outside::bandcamp::Track {
            n,
            title: title.into(),
            artist: None,
            duration_secs: Some(60.0),
            stream: Some(format!("http://127.0.0.1:9/{n}")),
            page: None,
        };
        cratarr_outside::bandcamp::Bandcamp::get().keep(cratarr_outside::bandcamp::Album {
            url: page.into(),
            title: "Fake".into(),
            artist: "Faker".into(),
            cover: None,
            tracks: vec![track(1, "One"), track(2, "Two"), track(3, "Three")],
            released: None,
            label: None,
            account: None,
            about: None,
            credits: None,
            tags: Vec::new(),
        });
        let id = |n: u32| cratarr_outside::bandcamp::track_id(page, n);
        let one = QueueTrack { source: "bandcamp".into(), id: id(1), name: "One".into(), artist: Some("Faker".into()), album: Some("Fake".into()), ..QueueTrack::default() };
        let own = QueueTrack { source: "cratarr".into(), id: "tr-1".into(), name: "Own".into(), ..QueueTrack::default() };
        p.command("tablet", Command::play(vec![one, own], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        // Play next with a preview as a page sends it; Add to queue with one by its id alone (Home Assistant's): named
        // from its album's page.
        let next: Command = serde_json::from_value(serde_json::json!({ "command": "add", "how": "next", "tracks": [{ "source": "bandcamp", "id": id(2), "name": "Two" }] })).unwrap();
        p.command("tablet", next, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let last: Command = serde_json::from_value(serde_json::json!({ "command": "add", "how": "last", "tracks": [{ "source": "bandcamp", "id": id(3) }] })).unwrap();
        p.command("tablet", last, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        // A whole Bandcamp album by its id, as an album of the library's is added.
        let album: Command = serde_json::from_value(serde_json::json!({ "command": "add", "how": "last", "album": id(0) })).unwrap();
        p.command("tablet", album, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();

        let queue = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue.unwrap();
        assert_eq!(queue.len(), 7);
        let mut names: Vec<&str> = queue.iter().filter(|t| t.source == "bandcamp").map(|t| t.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["One", "One", "Three", "Three", "Two", "Two"]);
        let three = queue.iter().find(|t| t.id == id(3)).unwrap();
        assert_eq!((three.artist.as_deref(), three.album.as_deref(), three.album_id.clone()), (Some("Faker"), Some("Fake"), Some(id(0))));
        // The player is told them as they are, and streams them from Cratarr (`/api/stream/bandcamp/…`).
        let sent = told(&mut tablet).iter().map(|m| m.to_string()).collect::<Vec<_>>().join(" ");
        assert!(sent.contains(&id(2)) && sent.contains(&id(3)), "{sent}");
    }

    #[tokio::test]
    async fn home_assistant_adds_by_name_starts_a_radio_and_has_the_queues_pushed() {
        // Add by name, as play takes them; told to the player as tracks only.
        let c: Command = serde_json::from_str(r#"{"command":"add","playlist":"Chill","how":"next"}"#).unwrap();
        assert!(matches!(&c, Command::Add { from: PlayFrom { playlist: Some(p), .. }, tracks, .. } if p == "Chill" && tracks.is_empty()));
        let c: Command = serde_json::from_str(r#"{"command":"play","radio":true,"album":"al-x"}"#).unwrap();
        assert!(matches!(&c, Command::Play { from: PlayFrom { radio: true, album: Some(a), .. }, .. } if a == "al-x"));

        let p = play_on().await;
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() };
        let _tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let nothing: Command = serde_json::from_str(r#"{"command":"add","how":"last"}"#).unwrap();
        assert!(matches!(p.command("tablet", nothing, &cratarr_domain::serve::who::Acting::Cratarr).await, Err(ToggleError::Refused(_))), "nothing named, nothing given");
        // A radio from what plays: nothing plays.
        let radio: Command = serde_json::from_str(r#"{"command":"play","radio":true}"#).unwrap();
        assert!(matches!(p.command("tablet", radio, &cratarr_domain::serve::who::Acting::Cratarr).await, Err(ToggleError::Refused(m)) if m.starts_with("Nothing to start a radio from")));

        // The list goes out with every player, as the stream and the webhook send them.
        p.command("tablet", Command::play(vec![t("tr-1")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        // Left by a stop: a Play while one plays goes into it (decision 0033, amended).
        p.command("tablet", Command::Stop { moved_to: None, kept: false }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        p.command("tablet", Command::play(vec![t("tr-2")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let all = p.list_for(None, &cratarr_domain::serve::who::Acting::Cratarr);
        let tablet = all.iter().find(|v| v.name == "tablet").unwrap();
        assert_eq!(tablet.queues.as_ref().map(Vec::len), Some(2));
        assert!(tablet.queue.is_none(), "the tracks themselves only by name");
    }

    #[tokio::test]
    async fn a_queue_remembers_where_it_was_heard_and_is_found_by_it() {
        let p = play_on().await;
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() };
        let (_phone, mut tablet) = (p.connect("Phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap(), p.connect("Salon tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap());
        let car = Output { kind: "bluetooth".into(), name: Some("JVC KW-M560BT".into()) };
        // The phone in the car: its output said, and a play of no playlist or album named after the car's device.
        p.report("Phone", Report { index: -1, output: Some(car.clone()), ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!(p.get("Phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().output, Some(car.clone()));
        p.command("Phone", Command::play(vec![t("tr-1"), t("tr-2")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let version = p.get("Phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_version;
        p.report("Phone", Report { index: 0, version: Some(version), playing: true, output: Some(car.clone()), ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let q = p.get("Phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queues.unwrap().remove(0);
        assert_eq!(q.name, "JVC KW-M560BT");
        assert_eq!(q.played_on, vec![PlayedOn { player: "Phone".into(), kind: Some("bluetooth".into()), name: Some("JVC KW-M560BT".into()) }]);

        // Home: the phone's queue goes to the salon and is heard there too; the phone keeps it as it stood.
        p.command("Phone", Command::Handover { to: "Salon tablet".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let version = p.get("Salon tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_version;
        p.report("Salon tablet", Report { index: 0, version: Some(version), playing: true, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let heard: Vec<String> = p.get("Salon tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queues.unwrap()[0].played_on.iter().map(|o| o.player.clone()).collect();
        assert_eq!(heard, ["Phone", "Salon tablet"], "where it was heard moves with it");
        // Stopped, and something else in the salon; later "the car queue again": found by the car's device, played from where it
        // was. (A Play while it played would go into it: decision 0033, amended.)
        p.command("Salon tablet", Command::Stop { moved_to: None, kept: false }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        p.command("Salon tablet", Command::play(vec![t("tr-9")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        said(&mut tablet);
        let again = Command::Queue { id: String::new(), played_on: Some("jvc".into()) };
        p.command("Salon tablet", again, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let play = told(&mut tablet).into_iter().find(|m| m["command"] == "play").unwrap();
        assert_eq!((play["queue_name"].as_str(), play["paused"].as_bool()), (Some("JVC KW-M560BT"), None), "played");
        let nowhere = Command::Queue { id: String::new(), played_on: Some("kitchen".into()) };
        assert!(matches!(p.command("Salon tablet", nowhere, &cratarr_domain::serve::who::Acting::Cratarr).await, Err(ToggleError::Refused(m)) if m == "No queue played on kitchen."));
    }

    #[tokio::test]
    async fn a_device_in_local_mode_is_seen_and_steered_but_its_queue_is_not_cratarrs_to_change() {
        let p = play_on().await;
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() };
        let mut phone = p.connect("Phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.command("Phone", Command::play(vec![t("tr-1"), t("tr-2")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let version = p.get("Phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_version;
        p.report("Phone", Report { index: 1, version: Some(version), playing: true, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        said(&mut phone);

        // Local mode (decision 0052): its own music shows; Cratarr's queue waits as it was.
        let own = DeviceTrack { name: "Demo take".into(), artist: Some("Me".into()), album: None };
        let local = Report { mode: Some("device".into()), device_track: Some(own), playing: true, position_ms: 5_000, index: -1, ..Report::default() };
        p.report("Phone", local, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let v = p.get("Phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!((v.mode, v.title.as_deref(), v.artist.as_deref(), v.state, v.queue_length, v.index), ("device", Some("Demo take"), Some("Me"), "playing", 0, -1));
        assert!(v.track.is_none());
        // Steered: a pause reaches it; a stop is a pause there; an edit or a handover from it is refused.
        p.command("Phone", Command::Pause, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        p.command("Phone", Command::Stop { moved_to: None, kept: false }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(said(&mut phone), ["pause", "pause"]);
        let add = Command::Add { from: Default::default(), tracks: vec![t("tr-9")], at: None, after: None, how: None, now: false };
        assert!(matches!(p.command("Phone", add, &cratarr_domain::serve::who::Acting::Cratarr).await, Err(ToggleError::Refused(m)) if m == OWN_MUSIC));
        let _tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert!(matches!(p.command("Phone", Command::Handover { to: "tablet".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await, Err(ToggleError::Refused(m)) if m == OWN_MUSIC));

        // Back to Cratarr's music: its queue as it was.
        p.report("Phone", Report { index: 1, version: Some(version), playing: true, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let v = p.get("Phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!((v.mode, v.queue_length, v.index), ("cratarr", 2, 1));
    }

    #[tokio::test]
    async fn a_player_back_without_its_queue_before_it_connects_still_gets_it_back() {
        let p = play_on().await;
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() };
        let tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.command("tablet", Command::play(vec![t("tr-1"), t("tr-2"), t("tr-3")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let version = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_version;
        p.report("tablet", Report { index: 2, version: Some(version), playing: true, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();

        // Its app is updated and starts again by itself: it reports nothing queued before its connection is open (the
        // tablet at 13:23, 2026-10-19), and that is not taken.
        drop(tablet);
        p.report("tablet", Report { index: -1, queue: Some(Vec::new()), ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!(p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_length, 3, "not emptied before it is connected");
        let mut tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        said(&mut tablet);
        p.report("tablet", Report { index: -1, queue: Some(Vec::new()), ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let back = told(&mut tablet);
        let play = back.iter().find(|m| m["command"] == "play").expect("its queue given back once connected");
        assert_eq!((play["index"].as_u64(), play["tracks"].as_array().map(Vec::len)), (Some(2), Some(3)));
    }

    #[tokio::test]
    async fn a_generically_named_player_is_forgotten_an_hour_after_it_went_offline() {
        assert!(generic_name("Chrome on Android") && generic_name("Edge on Windows 2") && generic_name("Safari"));
        assert!(generic_name("Edge on Windows 3 2 2 2"), "renumbered again and again");
        assert!(generic_name("Chrome on Android (anna)") && generic_name("Edge on Windows 2 (bo)"), "with ownName's account (2026-12-01)");
        assert!(!generic_name("Salon tablet (anna)") && !generic_name("Chrome on Android (") && !generic_name("(anna)"), "a chosen name keeps its account");
        assert!(!generic_name("Salon tablet") && !generic_name("Chrome on the shelf") && !generic_name("Chromecast"));
        let p = play_on().await;
        let (_a, _b) = (p.connect("Chrome on Android", &cratarr_domain::serve::who::Acting::Cratarr).unwrap(), p.connect("Salon tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap());
        for (name, ago) in [("Chrome on Android", 3601), ("Salon tablet", 7200)] {
            let mut entries = p.entries();
            let e = entries.get_mut(name).unwrap();
            e.connection = None;
            e.offline_since = SystemTime::now().checked_sub(Duration::from_secs(ago));
        }
        let names: Vec<String> = p.list_for(None, &cratarr_domain::serve::who::Acting::Cratarr).into_iter().map(|v| v.name).collect();
        assert_eq!(names, ["Salon tablet"], "the default name went, the chosen one stays");
    }

    #[tokio::test]
    async fn a_group_plays_as_one_and_goes_on_without_its_leader() {
        let p = play_on().await;
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() };
        let (mut tablet, mut phone, mut kitchen) = (p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap(), p.connect("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap(), p.connect("kitchen", &cratarr_domain::serve::who::Acting::Cratarr).unwrap());
        // Each is told its group as it connects: none.
        for c in [&mut tablet, &mut phone, &mut kitchen] {
            assert_eq!(group_of(c), vec![None]);
        }
        assert!(matches!(p.command("phone", Command::Join { to: "tablet".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await, Err(ToggleError::Refused(_))), "not served");
        p.serve_sync_play(1704, 1000, Some("192.168.1.5".into()));
        p.command("tablet", Command::play(vec![t("tr-1"), t("tr-2")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        p.report("tablet", Report { index: 0, playing: true, volume: 80, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        told(&mut tablet);

        p.command("phone", Command::Join { to: "tablet".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let grouped = p.settings().grouped;
        assert!(grouped.contains("phone") && grouped.contains("tablet") && !grouped.contains("kitchen"), "ever in a group: {grouped:?}");
        let to_tablet = told(&mut tablet);
        assert_eq!((to_tablet[0]["leader"].as_str(), to_tablet[0]["host"].as_str()), (Some("tablet"), Some("192.168.1.5")));
        assert_eq!(group_of(&mut phone), vec![Some("tablet".to_string())]);
        // The phone shows the group's music, with its own name and volume.
        p.report("phone", Report { index: -1, volume: 30, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let v = p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!((v.name.as_str(), v.title.as_deref(), v.volume, v.group.as_deref()), ("phone", Some("tr-1"), 30, Some("tablet")));
        // A command to the phone is the group's; its volume its own.
        p.command("phone", Command::Next, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        p.command("phone", Command::Volume { level: 40 }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(said(&mut tablet), vec!["next"]);
        assert_eq!(said(&mut phone), vec!["volume"]);
        // An announcement to the phone is the group's too: the tablet, its leader, mixes it into the group's sound (the
        // 0.9 announce channel), with the caller's id or one of Cratarr's; one without a clip is refused.
        p.command("phone", Command::Announce { url: "http://ha/tts.mp3".into(), id: "ha-1".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let to_tablet = told(&mut tablet);
        assert_eq!((to_tablet[0]["command"].as_str(), to_tablet[0]["url"].as_str(), to_tablet[0]["id"].as_str()), (Some("announce"), Some("http://ha/tts.mp3"), Some("ha-1")));
        assert!(said(&mut phone).is_empty());
        p.command("tablet", Command::Announce { url: "http://ha/tts.mp3".into(), id: String::new() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(!told(&mut tablet)[0]["id"].as_str().unwrap().is_empty(), "Cratarr's own id");
        assert!(matches!(p.command("tablet", Command::Announce { url: " ".into(), id: String::new() }, &cratarr_domain::serve::who::Acting::Cratarr).await, Err(ToggleError::Refused(_))));
        // A group whose leader plays nothing: each of its players plays the clip itself, with the same id.
        p.report("tablet", Report { index: 0, playing: false, volume: 80, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.command("phone", Command::Announce { url: "http://ha/tts.mp3".into(), id: "ha-2".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let announced = |c: &mut Commands| told(c).into_iter().filter(|m| m["command"] == "announce").map(|m| m["id"].as_str().map(str::to_string)).collect::<Vec<_>>();
        assert_eq!(announced(&mut tablet), vec![Some("ha-2".to_string())]);
        assert_eq!(announced(&mut phone), vec![Some("ha-2".to_string())]);
        assert!(told(&mut kitchen).iter().all(|c| c["command"] != "announce"), "only the group's players");
        p.report("tablet", Report { index: 0, playing: true, volume: 80, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        // The group shows the leader's announcement, as it shows the leader's music.
        let playing = Announcing { id: "ha-1".into(), state: AnnounceState::Playing, error: None, timeline: None };
        p.report("tablet", Report { index: 0, playing: true, volume: 80, announce: Some(playing.clone()), ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!(p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().announce, Some(playing));

        // Joining the phone is joining the tablet's group; the tablet already leads it.
        p.command("kitchen", Command::Join { to: "phone".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(group_of(&mut kitchen), vec![Some("tablet".to_string())]);
        assert!(told(&mut tablet).is_empty());
        // A Kodi in a group shows as one, not as its leader's kind.
        p.entries().get_mut("kitchen").unwrap().kind = PlayerKind::Kodi;
        assert_eq!(p.get("kitchen", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().kind, "kodi");
        p.entries().get_mut("kitchen").unwrap().kind = PlayerKind::App;

        // The tablet leaves: the phone, joined longest, leads with the tablet's music; the tablet stops.
        p.command("tablet", Command::Leave, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let to_tablet = said(&mut tablet);
        assert_eq!((to_tablet.first().map(String::as_str), to_tablet.last().map(String::as_str)), (Some("group"), Some("stop")));
        let to_phone = told(&mut phone);
        assert_eq!(to_phone[0]["leader"], "phone");
        assert_eq!(to_phone[1]["command"], "play");
        assert_eq!(to_phone[1]["tracks"].as_array().unwrap().len(), 2);
        assert_eq!(group_of(&mut kitchen), vec![Some("phone".to_string())]);

        // A speaker delay: kept, shown, at most 500 ms.
        assert_eq!(p.set_delay("kitchen", 120, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap(), 120);
        assert_eq!(p.get("kitchen", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().delay_ms, 120);
        assert_eq!(p.set_delay("phone", 900, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap(), MAX_DELAY_MS);
        assert_eq!(cratarr_playing::snapcast::Groups::latency_of(p.as_ref(), "phone"), 500);
        p.set_delay("phone", 0, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(!p.settings().delays.contains_key("phone"));

        // The kitchen leaves: the phone, alone, plays on its own.
        p.command("kitchen", Command::Leave, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(group_of(&mut kitchen), vec![None]);
        assert_eq!(group_of(&mut phone), vec![None]);
        assert_eq!(p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().group, None);

        // Played on one player, a group ends: the music goes there and the others play alone.
        p.command("kitchen", Command::Join { to: "phone".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        p.command("tablet", Command::Join { to: "phone".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        told(&mut kitchen);
        told(&mut tablet);
        told(&mut phone);
        p.command("tablet", Command::Handover { to: "kitchen".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(p.list(&cratarr_domain::serve::who::Acting::Cratarr).iter().all(|v| v.group.is_none()));
        assert_eq!(said(&mut kitchen).iter().filter(|c| *c == "play").count(), 1);
        assert_eq!(said(&mut phone).last().map(String::as_str), Some("stop"));
    }

    #[tokio::test]
    async fn a_player_handed_away_from_while_offline_does_not_play_that_music_again() {
        let p = play_on().await;
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() };
        let mut tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let phone = p.connect("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.command("phone", Command::play(vec![t("tr-1"), t("tr-2")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let entries: Vec<String> = p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue.unwrap().iter().map(|t| t.entry.clone()).collect();
        let version = p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_version;
        let playing = |entry: &str| Report { index: 0, entry: Some(entry.into()), version: Some(version), playing: true, ..Report::default() };
        p.report("phone", playing(&entries[0]), &cratarr_domain::serve::who::Acting::Cratarr).unwrap();

        // The phone drops off; the music is handed over from it all the same (Cratarr holds its queue).
        drop(phone);
        p.command("phone", Command::Handover { to: "tablet".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(said(&mut tablet).iter().filter(|c| *c == "play").count(), 1);
        let v = p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!((v.state, v.playing, v.queue_length), ("stopped", false, 0), "stopped here, as the stop would have");

        // Back without a queue: nothing is given back.
        let mut phone = p.connect("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.report("phone", Report { index: -1, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert!(!said(&mut phone).iter().any(|c| c == "play" || c == "stop"));

        // Back still playing what moved: it is stopped.
        p.command("phone", Command::play(vec![t("tr-3")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let moved = p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue.unwrap()[0].entry.clone();
        drop(phone);
        p.command("phone", Command::Handover { to: "tablet".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let mut phone = p.connect("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        said(&mut phone);
        p.report("phone", playing(&moved), &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!(said(&mut phone), vec!["stop"]);

        // Back playing something started on it since: that plays on.
        p.command("phone", Command::play(vec![t("tr-4")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        drop(phone);
        p.command("phone", Command::Handover { to: "tablet".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let mut phone = p.connect("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        said(&mut phone);
        p.report("phone", playing("chosen-on-the-phone"), &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert!(said(&mut phone).is_empty());
    }

    #[tokio::test]
    async fn a_players_link_shows_how_its_connection_ended() {
        let p = play_on().await;
        let first = p.connect_app("phone", Some("c-1"), &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!(p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().link, LinkView::default());
        let second = p.connect_app("phone", Some("c-2"), &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!(p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().link.ended, Some("replaced"));
        // The replaced connection closing changes nothing.
        drop(first);
        assert!(p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().online);
        drop(second);
        let v = p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!((v.online, v.link.ended), (false, Some("closed")));
        assert!(v.link.offline_since.is_some() && v.link.ended_at.is_some());
        // Its own view, while its reports get through.
        let own = ReportedLink { failed: 3, last_error: Some("HTTP 401".into()), wait_why: Some("refused".into()), ..ReportedLink::default() };
        p.report("phone", Report { index: -1, link: Some(own.clone()), ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!(p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().link.own, Some(own));
        // Cratarr stopping: that is why the connections end.
        let _third = p.connect_app("phone", None, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!(p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().link.offline_since, None);
        p.stopping();
        assert_eq!(p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().link.ended, Some("server stopping"));
    }

    /// Players of accounts, connected: (name, account).
    fn owned(p: &Arc<PlayOn>, players: &[(&str, &str)]) -> Vec<Commands> {
        players
            .iter()
            .map(|(name, user)| {
                let c = p.connect(name, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
                p.entries().get_mut(*name).unwrap().owner = Some(user.to_string());
                c
            })
            .collect()
    }

    fn track(id: &str) -> QueueTrack {
        QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() }
    }

    /// The leader plays `ids` from the first, `position_ms` into it; its queue's version.
    async fn leading(p: &Arc<PlayOn>, name: &str, ids: &[&str], position_ms: u64) -> u64 {
        p.command(name, Command::play(ids.iter().map(|i| track(i)).collect(), 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let version = p.get(name, &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_version;
        p.report(name, Report { index: 0, version: Some(version), position_ms, duration_ms: Some(200_000), playing: true, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        version
    }

    fn last_play(c: &mut Commands) -> Option<serde_json::Value> {
        told(c).into_iter().rfind(|m| m["command"] == "play")
    }

    #[tokio::test]
    async fn one_opened_to_followers_is_listed_with_the_players_one_may_reach() {
        let p = play_on().await;
        let _players = owned(&p, &[("Ann phone", "ann"), ("Salon", "ann"), ("Bob phone", "bob")]);
        p.entries().get_mut("Salon").unwrap().shared = true;
        leading(&p, "Ann phone", &["tr-1"], 5_000).await;
        let open = |u: &str| u == "ann";
        let listed = |asker: &str, away: bool, open: &dyn Fn(&str) -> bool| {
            p.leaders(asker, away, open).into_iter().map(|l| (l.user, l.players.into_iter().map(|x| x.name).collect::<Vec<_>>())).collect::<Vec<_>>()
        };
        assert_eq!(listed("bob", false, &open), [("ann".to_string(), vec!["Ann phone".to_string(), "Salon".to_string()])]);
        assert_eq!(listed("bob", true, &open), [("ann".to_string(), vec!["Ann phone".to_string()])], "another's shared player, away: left out");
        assert!(listed("bob", false, &|_: &str| false).is_empty(), "not open to followers: absent");
        assert!(listed("ann", false, &|_: &str| true).iter().all(|(u, _)| u != "ann"), "never the asker");
        let ann = p.leaders("bob", false, &open).remove(0);
        assert_eq!(ann.players[0].track.as_ref().map(|t| t.id.as_str()), Some("tr-1"));
    }

    #[tokio::test]
    async fn a_follower_plays_the_leaders_track_where_the_leader_is_and_asks_instead_of_editing() {
        let p = play_on().await;
        let mut players = owned(&p, &[("Ann phone", "ann"), ("Bob phone", "bob")]);
        let bob = &mut players[1];
        let version = leading(&p, "Ann phone", &["tr-1", "tr-2"], 30_000).await;
        said(bob);
        let to = FollowTarget { user: "ann".into(), player: "Ann phone".into() };
        assert!(p.follow("bob", "Bob phone", to.clone(), false, false).is_err(), "not open to followers");
        assert!(p.follow("ann", "Bob phone", to.clone(), false, true).is_err(), "only one's own player follows");
        p.follow("bob", "Bob phone", to.clone(), false, true).unwrap();
        let play = last_play(bob).expect("put in line at once");
        assert_eq!(play["tracks"].as_array().map(Vec::len), Some(1), "the leader's one track");
        assert_eq!(play["tracks"][0]["id"], "tr-1");
        let at = play["position_ms"].as_u64().unwrap();
        assert!((30_000..31_000).contains(&at), "where the leader is now: {at}");
        assert!(play.get("paused").is_none(), "playing, as the leader is");
        assert_eq!(p.get("Bob phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().following, Some(to.clone()));
        assert_eq!(p.get("Ann phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().followers, ["bob"]);

        // Only the leader edits the queue: Next, Previous and the queue's edits are refused.
        for c in [
            Command::Next,
            Command::Previous,
            Command::Add { from: PlayFrom::default(), tracks: vec![track("tr-9")], at: None, after: None, how: Some("next".into()), now: false },
            Command::Remove { index: Some(0), entry: None, then: Default::default() },
            Command::Upcoming { tracks: Vec::new(), shuffled: None },
        ] {
            let refused = p.answer("Bob phone", c, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap_err();
            assert!(matches!(refused, ToggleError::Refused(_)));
            assert_eq!(refused.to_string(), "Following ann: ask for a track instead.");
        }

        // The leader seeks and pauses: the follower too.
        p.report("Ann phone", Report { index: 0, version: Some(version), position_ms: 90_000, duration_ms: Some(200_000), playing: false, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let play = last_play(bob).expect("the leader's change");
        assert_eq!((play["position_ms"].as_u64(), play["paused"].as_bool()), (Some(90_000), Some(true)));
        // Its next track, playing.
        p.report("Ann phone", Report { index: 1, version: Some(version), position_ms: 0, duration_ms: Some(200_000), playing: true, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let play = last_play(bob).expect("the leader's next track");
        assert_eq!((play["tracks"][0]["id"].as_str(), play.get("paused")), (Some("tr-2"), None));

        // More than two seconds off: sought back to the leader.
        p.entries().get_mut("Bob phone").unwrap().lined = None;
        let mine = p.get("Bob phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_version;
        p.report("Bob phone", Report { index: 0, version: Some(mine), position_ms: 9_000, duration_ms: Some(200_000), playing: true, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let seek = told(bob).into_iter().rfind(|m| m["command"] == "seek").expect("sought back");
        assert!(seek["position_ms"].as_u64().unwrap() < 2_000);

        // Its pause is its own; its resume catches up with the leader.
        p.command("Bob phone", Command::Pause, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(said(bob).contains(&"pause".to_string()));
        assert!(p.entries()["Bob phone"].held);
        p.command("Bob phone", Command::Resume, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let play = last_play(bob).expect("caught up");
        assert_eq!((play["tracks"][0]["id"].as_str(), play.get("paused")), (Some("tr-2"), None));

        // Stopped: its own again, and its plays since are its own.
        assert!(p.unfollow("bob", "Bob phone").unwrap());
        assert_eq!(p.get("Bob phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().following, None);
        assert!(p.get("Ann phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().followers.is_empty());
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
        assert!(p.was_following("Bob phone", now - 3), "a play told later is known as heard while following");
        assert!(!p.was_following("Bob phone", now + 10));
        let add = Command::Add { from: PlayFrom::default(), tracks: vec![track("tr-9")], at: None, after: None, how: Some("next".into()), now: false };
        assert!(p.answer("Bob phone", add, &cratarr_domain::serve::who::Acting::Cratarr).await.is_ok());
    }

    /// SCENARIOS-PLAIN P1: a page's toggle while it switches devices says `plain`, and the player it reaches is told so,
    /// wherever the server sends it: to the player, to its group's leader, to a device in local mode, and from a
    /// follower's pause. Every other toggle says none.
    #[tokio::test]
    async fn a_plain_toggle_reaches_the_player_plain_wherever_it_goes() {
        let cratarr = &cratarr_domain::serve::who::Acting::Cratarr;
        let plain = || Command::Toggle { plain: true };
        // The wire: read and written as the page sends it; without it, as before.
        assert_eq!(serde_json::from_str::<Command>(r#"{"command":"toggle","plain":true}"#).unwrap(), plain());
        assert_eq!(serde_json::to_string(&plain()).unwrap(), r#"{"command":"toggle","plain":true}"#);
        assert_eq!(serde_json::from_str::<Command>(r#"{"command":"toggle"}"#).unwrap(), Command::Toggle { plain: false });
        assert_eq!(serde_json::to_string(&Command::Toggle { plain: false }).unwrap(), r#"{"command":"toggle"}"#);
        // A command goes out with its version beside it (`tell`); the version is not what this test reads.
        let bare = |told: Vec<serde_json::Value>| {
            told.into_iter()
                .map(|mut m| {
                    m.as_object_mut().map(|o| o.remove("version"));
                    m
                })
                .collect::<Vec<_>>()
        };
        let toggles = |c: &mut Commands| bare(told(c)).into_iter().filter(|m| m["command"] == "toggle").collect::<Vec<_>>();

        // To the player itself, and to a group's leader through one of its players.
        let p = play_on().await;
        let (mut tablet, mut phone) = (p.connect("tablet", cratarr).unwrap(), p.connect("phone", cratarr).unwrap());
        p.serve_sync_play(1704, 1000, None);
        leading(&p, "tablet", &["tr-1", "tr-2"], 0).await;
        told(&mut tablet);
        p.command("tablet", plain(), cratarr).await.unwrap();
        p.command("tablet", Command::Toggle { plain: false }, cratarr).await.unwrap();
        assert_eq!(toggles(&mut tablet), [serde_json::json!({ "command": "toggle", "plain": true }), serde_json::json!({ "command": "toggle" })], "the player");
        p.command("phone", Command::Join { to: "tablet".into() }, cratarr).await.unwrap();
        told(&mut tablet);
        told(&mut phone);
        p.command("phone", plain(), cratarr).await.unwrap();
        assert_eq!(toggles(&mut tablet), [serde_json::json!({ "command": "toggle", "plain": true })], "the group's leader");
        assert!(toggles(&mut phone).is_empty(), "the group's command is its leader's");

        // To a device in local mode (decision 0052): passed on as it came.
        let p = play_on().await;
        let mut own = p.connect("Phone", cratarr).unwrap();
        let local = Report { mode: Some("device".into()), playing: true, index: -1, ..Report::default() };
        p.report("Phone", local, cratarr).unwrap();
        told(&mut own);
        p.command("Phone", plain(), cratarr).await.unwrap();
        assert_eq!(toggles(&mut own), [serde_json::json!({ "command": "toggle", "plain": true })], "local mode");

        // From a follower that plays (decision 0079): its pause is its own, and at once where it was plain.
        let p = play_on().await;
        let mut players = owned(&p, &[("Ann phone", "ann"), ("Bob phone", "bob")]);
        leading(&p, "Ann phone", &["tr-1"], 0).await;
        p.follow("bob", "Bob phone", FollowTarget { user: "ann".into(), player: "Ann phone".into() }, false, true).unwrap();
        let bob = &mut players[1];
        p.entries().get_mut("Bob phone").unwrap().report.playing = true;
        told(bob);
        p.command("Bob phone", plain(), cratarr).await.unwrap();
        assert_eq!(bare(told(bob)), [serde_json::json!({ "command": "toggle", "plain": true })], "a follower's plain pause");
        assert!(p.entries()["Bob phone"].held, "held, as its pause");
        p.entries().get_mut("Bob phone").unwrap().held = false;
        p.command("Bob phone", Command::Toggle { plain: false }, cratarr).await.unwrap();
        assert_eq!(said(bob), ["pause"], "an ordinary toggle pauses as it did");
    }

    #[tokio::test]
    async fn a_play_of_something_else_ends_the_following_and_a_closed_leader_ends_it_too() {
        let p = play_on().await;
        let _players = owned(&p, &[("Ann phone", "ann"), ("Bob phone", "bob"), ("Bob tablet", "bob")]);
        leading(&p, "Ann phone", &["tr-1"], 0).await;
        let to = FollowTarget { user: "ann".into(), player: "Ann phone".into() };
        p.follow("bob", "Bob phone", to.clone(), false, true).unwrap();
        let back = FollowTarget { user: "bob".into(), player: "Bob phone".into() };
        assert!(p.follow("ann", "Ann phone", back, false, true).is_err(), "no chains");
        p.command("Bob phone", Command::play(vec![track("tr-7")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(p.following_of("Bob phone"), None, "its owner played something else: it follows no one");
        p.follow("bob", "Bob phone", to.clone(), false, true).unwrap();
        p.follow("bob", "Bob tablet", to, false, true).unwrap();
        p.end_following_of("ann");
        assert_eq!((p.following_of("Bob phone"), p.following_of("Bob tablet")), (None, None), "Others may follow me turned off");
    }

    #[tokio::test]
    async fn a_queue_request_waits_for_its_leader_and_goes_where_it_says() {
        use cratarr_playing::app::queue_requests::{Asker, KEEP_SECS, State as Asked};
        let p = play_on().await;
        let mut players = owned(&p, &[("Ann phone", "ann"), ("Bob phone", "bob")]);
        leading(&p, "Ann phone", &["tr-1", "tr-2"], 0).await;
        let bob = Asker::User("bob".into());
        let r = p.ask_for(bob.clone(), "Ann phone", "ann", track("tr-9"), "next", None, false, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
        assert_eq!(r.state, Asked::Pending);
        assert_eq!(p.requests.waiting_for("ann", Some("Ann phone")).len(), 1);
        assert_eq!(p.get("Ann phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_requests, 1, "the leader's player carries the count");
        // Only the leader answers (or an administrator).
        assert!(matches!(p.accept(&r.id, "carl", false).await, Err(ToggleError::Forbidden(_))));
        said(&mut players[1]);
        assert_eq!(p.accept(&r.id, "ann", false).await.unwrap().state, Asked::Accepted);
        let queue = p.get("Ann phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue.unwrap();
        assert_eq!((queue[1].id.as_str(), queue[1].lane), ("tr-9", Some(cratarr_rules::QueueLane::Next)), "played next");
        let notice = |c: &mut Commands| told(c).into_iter().filter(|m| m["command"] == "notice").map(|m| m["text"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(notice(&mut players[1]), ["ann added your request: tr-9"], "the asker's app is told");
        assert_eq!(p.get("Ann phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_requests, 0);

        let r = p.ask_for(bob.clone(), "Ann phone", "ann", track("tr-8"), "last", None, false, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
        assert_eq!(p.decline(&r.id, "ann", false).unwrap().state, Asked::Declined);
        assert!(p.requests.waiting_for("ann", None).is_empty(), "out of the leader's list at once");
        assert_eq!(p.requests.of_user("bob").iter().find(|q| q.id == r.id).unwrap().state, Asked::Declined, "the asker sees it declined");
        assert_eq!(notice(&mut players[1]), ["ann declined: tr-8"]);
        let r = p.ask_for(bob.clone(), "Ann phone", "ann", track("tr-8"), "last", None, false, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
        assert!(p.decline(&r.id, "carl", true).is_ok(), "an administrator answers too");

        // Marked by the leader: straight in, at the end as asked.
        let r = p.ask_for(bob.clone(), "Ann phone", "ann", track("tr-6"), "last", None, true, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
        assert_eq!(r.state, Asked::Accepted);
        assert_eq!(p.get("Ann phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue.unwrap().iter().filter(|t| t.id == "tr-6").count(), 1);

        // Two hours on, a request has expired.
        let r = p.ask_for(bob, "Ann phone", "ann", track("tr-5"), "next", None, false, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
        p.requests.age(&r.id, KEEP_SECS);
        assert!(p.accept(&r.id, "ann", false).await.is_err());
        assert_eq!(p.get("Ann phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_requests, 0);
    }

    #[tokio::test]
    async fn an_accepted_request_says_who_asked_wherever_its_entry_goes() {
        use cratarr_playing::app::queue_requests::Asker;
        let p = play_on().await;
        let mut players = owned(&p, &[("Ann phone", "ann"), ("Bob phone", "bob")]);
        leading(&p, "Ann phone", &["tr-1", "tr-2"], 0).await;
        let queue = |p: &Arc<PlayOn>| p.get("Ann phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue.unwrap();
        let who = |q: &[QueueTrack], id: &str| q.iter().find(|t| t.id == id).and_then(|t| t.asked_by.clone());

        // Who asked is the server's to say: what the asker sends is not taken.
        let sent = QueueTrack { asked_by: Some("carl".into()), ..track("tr-9") };
        let r = p.ask_for(Asker::User("bob".into()), "Ann phone", "ann", sent, "next", None, false, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
        assert_eq!(r.track.asked_by, None);
        p.accept(&r.id, "ann", false).await.unwrap();
        let add = told(&mut players[0]).into_iter().rfind(|m| m["command"] == "add").expect("the leader's player told");
        assert_eq!(add["tracks"][0]["asked_by"], "bob");
        // A guest's, accepted at once; an ordinary add says nothing.
        p.ask_for(Asker::Guest("Sam".into()), "Ann phone", "ann", track("tr-8"), "last", Some("tok".into()), true, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
        let plain = Command::Add { from: PlayFrom::default(), tracks: vec![track("tr-7")], at: None, after: None, how: Some("last".into()), now: false };
        p.command("Ann phone", plain, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let q = queue(&p);
        assert_eq!((who(&q, "tr-9").as_deref(), who(&q, "tr-8").as_deref()), (Some("bob"), Some("Guest Sam")));
        assert_eq!((who(&q, "tr-7"), who(&q, "tr-1")), (None, None));
        assert!(serde_json::to_value(&q[0]).unwrap().get("asked_by").is_none(), "left out where none asked");

        // Moved to the end.
        let entry = q.iter().find(|t| t.id == "tr-9").unwrap().entry.clone();
        p.command("Ann phone", Command::Move { from: None, to: Some(q.len() - 1), entry: Some(entry.clone()), after: None }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let q = queue(&p);
        assert_eq!((q.last().map(|t| t.entry.as_str()), who(&q, "tr-9").as_deref()), (Some(entry.as_str()), Some("bob")));

        // The player sends its queue back, reordered, with it; and an app from before it, without it.
        let mut reported = q.clone();
        reported[1..].reverse();
        let version = p.get("Ann phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_version;
        p.report("Ann phone", Report { index: 0, version: Some(version), playing: true, queue: Some(reported.clone()), ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let q = queue(&p);
        assert_eq!(q.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), reported.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), "taken");
        assert_eq!((who(&q, "tr-9").as_deref(), who(&q, "tr-8").as_deref()), (Some("bob"), Some("Guest Sam")));
        let mut old: Vec<QueueTrack> = reported.iter().map(|t| QueueTrack { asked_by: None, ..t.clone() }).collect();
        old[1..].reverse();
        let version = p.get("Ann phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_version;
        p.report("Ann phone", Report { index: 0, version: Some(version), playing: true, queue: Some(old), ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let q = queue(&p);
        assert_eq!((who(&q, "tr-9").as_deref(), who(&q, "tr-8").as_deref()), (Some("bob"), Some("Guest Sam")), "the entry keeps it");

        // Left behind by a stop for something new, then taken up again from the queue history. (A Play while it plays would
        // go into it: decision 0033, amended.)
        let id = p.get("Ann phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queues.unwrap()[0].id.clone();
        p.command("Ann phone", Command::Stop { moved_to: None, kept: false }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        p.command("Ann phone", Command::play(vec![track("tr-5")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(queue(&p)[0].id, "tr-5");
        p.command("Ann phone", Command::Queue { id, played_on: None }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(who(&queue(&p), "tr-9").as_deref(), Some("bob"));

        // Back without a queue (its app updated): given back with it.
        drop(players.remove(0));
        let mut ann = p.connect("Ann phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        said(&mut ann);
        p.report("Ann phone", Report { index: -1, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let play = told(&mut ann).into_iter().find(|m| m["command"] == "play").expect("its queue given back");
        let asked: Vec<&str> = play["tracks"].as_array().unwrap().iter().filter_map(|t| t["asked_by"].as_str()).collect();
        assert_eq!(asked.len(), 2);
        assert!(asked.contains(&"bob") && asked.contains(&"Guest Sam"));
    }

    #[tokio::test]
    async fn a_handover_tells_the_player_it_left_where_the_music_went_until_it_plays_again() {
        let p = play_on().await;
        let (mut phone, mut tablet) = (p.connect("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap(), p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap());
        p.command("phone", Command::play(vec![track("tr-1"), track("tr-2")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        said(&mut phone);
        p.command("phone", Command::Handover { to: "tablet".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let stop = told(&mut phone).into_iter().find(|m| m["command"] == "stop").expect("stopped");
        assert_eq!(stop["moved_to"], "tablet");
        let moved = p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().moved_to.expect("its view says where the music went");
        assert_eq!(moved.player, "tablet");
        assert!(moved.at > 0);
        assert_eq!(p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().moved_to, None);
        assert_eq!(p.moved_on("phone"), "tablet");

        // An announcement to it goes where the music is.
        said(&mut tablet);
        p.command("phone", Command::Announce { url: "http://ha/tts.mp3".into(), id: "ha-1".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(said(&mut tablet), vec!["announce"]);
        assert!(!said(&mut phone).contains(&"announce".to_string()));

        // Played again (here, the music handed back): no longer.
        p.command("tablet", Command::Handover { to: "phone".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().moved_to, None, "a play to it clears it");
        assert_eq!(p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().moved_to.map(|m| m.player).as_deref(), Some("phone"));
        // A report that it plays clears it too.
        let version = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_version;
        p.report("tablet", Report { index: -1, version: Some(version), playing: false, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert!(p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().moved_to.is_some(), "stopped: still shown");
        p.command("tablet", Command::play(vec![track("tr-9")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        p.entries().get_mut("tablet").unwrap().moved_to = Some((MovedTo { player: "phone".into(), at: 1 }, Instant::now()));
        let version = p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_version;
        p.report("tablet", Report { index: 0, version: Some(version), playing: true, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        assert_eq!(p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().moved_to, None, "playing again");

        // Five minutes on, it is no longer shown.
        p.command("phone", Command::Handover { to: "tablet".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().moved_to.is_some());
        p.entries().get_mut("phone").unwrap().moved_to.as_mut().unwrap().1 = Instant::now().checked_sub(MOVED_SHOWN + Duration::from_secs(1)).unwrap();
        assert_eq!(p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().moved_to, None);
        assert_eq!(p.moved_on("phone"), "phone");

        // Any other stop names nothing.
        told(&mut tablet);
        p.command("tablet", Command::Stop { moved_to: None, kept: false }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let stop = told(&mut tablet).into_iter().find(|m| m["command"] == "stop").unwrap();
        assert!(stop.get("moved_to").is_none());
        assert_eq!(p.get("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().moved_to, None);
    }

    #[tokio::test]
    async fn a_player_asleep_at_the_handover_is_told_where_the_music_went_as_it_wakes() {
        let p = play_on().await;
        let mut tablet = p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let phone = p.connect("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        p.command("phone", Command::play(vec![track("tr-1"), track("tr-2")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let entry = p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue.unwrap()[0].entry.clone();
        let version = p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_version;
        p.report("phone", Report { index: 0, entry: Some(entry.clone()), version: Some(version), playing: true, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        drop(phone);
        p.command("phone", Command::Handover { to: "tablet".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(said(&mut tablet).iter().filter(|c| *c == "play").count(), 1);
        // Back: its view says so at once, and its stop names where the music went.
        let mut phone = p.connect("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        said(&mut phone);
        assert_eq!(p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().moved_to.map(|m| m.player).as_deref(), Some("tablet"));
        p.report("phone", Report { index: 0, entry: Some(entry), version: Some(version), playing: true, ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        let stop = told(&mut phone).into_iter().find(|m| m["command"] == "stop").expect("stopped on its return");
        assert_eq!(stop["moved_to"], "tablet");
        assert_eq!(stop["kept"], true, "its queue kept to go on with later");
        assert_eq!(p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().moved_to.map(|m| m.player).as_deref(), Some("tablet"), "still shown");
    }

    #[tokio::test]
    async fn a_sleep_timer_goes_with_the_music() {
        let p = play_on().await;
        let (mut phone, mut tablet) = (p.connect("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap(), p.connect("tablet", &cratarr_domain::serve::who::Acting::Cratarr).unwrap());
        p.command("phone", Command::play(vec![track("tr-1")], 0, 0), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let version = p.get("phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_version;
        let sleep = Sleep { at_ms: Some(1_900_000_000_000), end_of_track: false };
        p.report("phone", Report { index: 0, version: Some(version), playing: true, sleep: Some(sleep), ..Report::default() }, &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        told(&mut phone);
        p.command("phone", Command::Handover { to: "tablet".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let there = told(&mut tablet).into_iter().find(|m| m["command"] == "sleep").expect("the timer told there");
        assert_eq!(there["at_ms"].as_u64(), Some(1_900_000_000_000));
        let here: Vec<serde_json::Value> = told(&mut phone);
        let cleared = here.iter().position(|m| m["command"] == "sleep").expect("cleared here");
        assert!(here[cleared]["at_ms"].is_null() && here[cleared].get("end_of_track").is_none());
        assert!(here.iter().position(|m| m["command"] == "stop").is_some_and(|s| s > cleared), "before its stop");
    }

    #[tokio::test]
    async fn followers_and_requests_go_with_the_music() {
        use cratarr_playing::app::queue_requests::Asker;
        let p = play_on().await;
        let mut players = owned(&p, &[("Ann phone", "ann"), ("Salon", "ann"), ("Bob phone", "bob"), ("Carl phone", "carl")]);
        p.entries().get_mut("Salon").unwrap().shared = true;
        leading(&p, "Ann phone", &["tr-1", "tr-2"], 30_000).await;
        let ann = FollowTarget { user: "ann".into(), player: "Ann phone".into() };
        p.follow("bob", "Bob phone", ann.clone(), false, true).unwrap();
        // Carl follows from away: Ann's phone is no shared device, so that may be.
        p.follow("carl", "Carl phone", ann.clone(), true, true).unwrap();
        let r = p.ask_for(Asker::User("bob".into()), "Ann phone", "ann", track("tr-9"), "next", None, false, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
        for c in players.iter_mut() {
            told(c);
        }

        p.command("Ann phone", Command::Handover { to: "Salon".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        // Bob follows the Salon now, put in line at once where the music is.
        assert_eq!(p.following_of("Bob phone"), Some(FollowTarget { user: "ann".into(), player: "Salon".into() }));
        let play = last_play(&mut players[2]).expect("put in line with the Salon");
        assert_eq!(play["tracks"][0]["id"], "tr-1");
        let at = play["position_ms"].as_u64().unwrap();
        assert!((30_000..31_000).contains(&at), "where the music is: {at}");
        assert_eq!(p.get("Salon", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().followers, ["bob"]);
        // Carl, away, may not follow a shared device: no longer following, and told.
        assert_eq!(p.following_of("Carl phone"), None);
        let notices: Vec<String> = told(&mut players[3]).into_iter().filter(|m| m["command"] == "notice").map(|m| m["text"].as_str().unwrap().to_string()).collect();
        assert_eq!(notices, ["ann's music moved to Salon"]);
        // The request waits on the Salon, for Ann.
        assert_eq!(p.requests.get(&r.id).map(|q| q.player).as_deref(), Some("Salon"));
        assert_eq!(p.requests.waiting_for("ann", Some("Salon")).len(), 1);
        assert_eq!(p.get("Salon", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().queue_requests, 1);
    }

    #[tokio::test]
    async fn a_follower_handing_its_music_over_follows_on_there() {
        let p = play_on().await;
        let mut players = owned(&p, &[("Ann phone", "ann"), ("Bob phone", "bob"), ("Bob tablet", "bob")]);
        leading(&p, "Ann phone", &["tr-1"], 10_000).await;
        let ann = FollowTarget { user: "ann".into(), player: "Ann phone".into() };
        p.follow("bob", "Bob phone", ann.clone(), false, true).unwrap();
        told(&mut players[2]);
        p.command("Bob phone", Command::Handover { to: "Bob tablet".into() }, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(p.following_of("Bob tablet"), Some(ann));
        assert_eq!(p.following_of("Bob phone"), None);
        let play = last_play(&mut players[2]).expect("in line with Ann");
        assert_eq!(play["tracks"][0]["id"], "tr-1");
        assert!(play["position_ms"].as_u64().unwrap() >= 10_000);
        assert_eq!(p.get("Ann phone", &cratarr_domain::serve::who::Acting::Cratarr).unwrap().followers, ["bob"]);
    }

    /// Signing in on, with ann and bob, ann's Kitchen and bob's Den connected (A3 (a), A4.1).
    async fn two_accounts_players() -> (Arc<PlayOn>, Vec<Commands>) {
        let p = play_on().await;
        let accounts = p.accounts.clone().expect("its accounts");
        accounts.users.create("ann", "a-test-password", true).unwrap();
        accounts.users.create("bob", "a-test-password", false).unwrap();
        accounts.sessions.set_required(true).unwrap();
        assert!(accounts.sign_in_required());
        let held = vec![p.connect("Kitchen", &cratarr_domain::serve::who::Acting::Cratarr).unwrap(), p.connect("Den", &cratarr_domain::serve::who::Acting::Cratarr).unwrap()];
        p.own("Kitchen", "ann");
        p.own("Den", "bob");
        (p, held)
    }

    fn names(listed: Vec<PlayerView>) -> Vec<String> {
        listed.into_iter().map(|v| v.name).collect()
    }

    /// A3 (a), 0.19's changes: a pass of Cratarr's own reads the players as Cratarr, and lists every account's, never none (an
    /// account's "none" read as nobody's). Passed when written; a guard against falling back.
    #[tokio::test]
    async fn cratarrs_own_sweep_lists_every_accounts_players() {
        let (p, _held) = two_accounts_players().await;
        assert_eq!(names(p.list(&cratarr_domain::serve::who::Acting::Cratarr)), ["Den", "Kitchen"]);
    }

    /// A4.1, 0.19's changes: bob's request spawns a task that lists the players; it lists, and may claim, bob's alone, never
    /// ann's. Passed when written; a guard against falling back.
    #[tokio::test]
    async fn a_spawned_listing_for_bob_lists_bobs_players_alone() {
        let (p, _held) = two_accounts_players().await;
        let bob = cratarr_domain::serve::who::Acting::Account { account: AccountId::from_raw("bob"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true };
        let (on, asks) = (p.clone(), bob.clone());
        let listed = cratarr_core::run::spawn(async move { on.list(&asks) }).await.unwrap();
        assert_eq!(names(listed), ["Den"]);
        assert!(matches!(p.report("Kitchen", Report::default(), &bob), Err(ToggleError::NameTaken(_))), "ann's player is not his to claim");
        assert!(p.report("Den", Report::default(), &bob).is_ok(), "his own is");
    }
}
