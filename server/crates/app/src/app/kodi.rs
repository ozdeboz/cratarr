//! Play on Kodi (the owner, 2026-10-16): a Kodi as one of Play On's players, driven by Cratarr itself over Kodi's
//! JSON-RPC (HTTP, "Allow remote control via HTTP"). Nothing is installed on Kodi: Cratarr fills Kodi's music playlist
//! with its tracks' addresses (`/api/file/...`, which Kodi streams and seeks in), and plays, pauses, skips and seeks it.
//!
//! The driver joins Play On as the app does (`PlayOn::connect_kodi`): Cratarr's commands come to it as to any player,
//! and it reports what Kodi plays, read every second while it plays. A Kodi out of reach is offline; the driver tries
//! again every few seconds. What Kodi does on its own (a film) is not Cratarr's: it reports nothing playing then.
//!
//! In a group (decision 0037, amended: the owner), a Kodi follows and never leads: it plays the group's sound as one
//! long WAV from Cratarr (`snapcast::listen`), silenced at once at a break as the others are, and kept in line from
//! its own time in the stream: Cratarr skips or pads a few milliseconds of what it sends.
//!
//! A long queue (a playlist of hundreds) takes Kodi a while to take in (it looks up every address): Kodi's playlist
//! holds the queue's first tracks, as many as the playing one needs, at once; the rest follows a chunk at a time
//! between the reads.
//!
//! Kodi sends no sign-in: its addresses are signed links (decision 0043), good for a day. Its playlist is kept good: an
//! address with less than half a day left, or signed before Cratarr started again in another form, is signed anew in
//! place, the nearest to play first, a few at a time between the reads (`renew_step`).
//!
//! Not on Kodi: Radio and Autoplay (the app's player inserts them).
#[cfg(test)]
use std::time::Duration;
#[cfg(test)]
use serde_json::{Value, json};

#[cfg(test)]
use cratarr_base::{app::playon_base::Command, app::playon_base::QueueTrack};

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_playing::app::kodi::testing::{FakeKodi, fake, t};
    use std::sync::{Arc, Mutex};
    use cratarr_playing::app::kodi::Driver;
    use cratarr_playing::app::kodi::KodiConfig;
    use cratarr_playing::app::kodi::address;

    /// A Cratarr server of its own (nothing on disk): what signs the addresses a driver hands Kodi.
    fn server() -> Arc<cratarr_served::serve::Serve> {
        cratarr_served::serve::Serve::open(None, &|_| None).unwrap()
    }

    /// The Bedroom's driver, nothing kept in it, the fake Kodi it drives, and the server whose addresses it hands over.
    async fn bedroom() -> (Driver, Arc<Mutex<FakeKodi>>, Arc<cratarr_served::serve::Serve>) {
        let (url, kodi) = fake().await;
        let cfg = KodiConfig { name: "Bedroom".into(), url, stream_from: "http://192.168.1.5:8081".into(), ..KodiConfig::default() };
        let served = server();
        (Driver::new(&cfg, Vec::new(), served.accounts.clone()), kodi, served)
    }

    /// An address Kodi was handed, without its signature (its path's head, 0.18.8), which is checked as `served`'s (decision
    /// 0043); its query as it was.
    fn unsigned(served: &cratarr_served::serve::Serve, file: &str) -> String {
        let mut u = reqwest::Url::parse(file).expect("an address");
        let (exp, plain) = cratarr_accounts::serve::access::split_signed(u.path()).map(|(exp, _, plain)| (exp, plain.to_string())).expect("signed");
        u.set_path(&plain);
        let bare = u.to_string();
        assert_eq!(cratarr_accounts::serve::access::sign_with(&served.accounts.sessions.link_secret().unwrap(), &bare, exp), file, "signed by its own server");
        bare
    }

    /// An edit that names an entry Kodi's queue does not hold does nothing, whatever stands at its number, and the queue goes whole with
    /// the next report: the two differ, and Cratarr is told.
    #[tokio::test]
    async fn an_edit_of_an_entry_kodi_does_not_hold_hits_no_other_track() {
        let (url, kodi) = fake().await;
        let cfg = KodiConfig { name: "Bedroom".into(), url: format!("{url}/jsonrpc"), stream_from: "http://192.168.1.5:8081".into(), ..KodiConfig::default() };
        let mut d = Driver::new(&cfg, Vec::new(), server().accounts.clone());
        d.run(Command::play(vec![t("tr-1"), t("tr-2"), t("tr-3")], 0, 0)).await.unwrap();
        d.now = d.read().await.unwrap();
        assert!(d.report().queue.is_some(), "told once after the play");
        let gone = || Some("e-gone".to_string());
        for c in [
            Command::Remove { index: Some(1), entry: gone(), then: Default::default() },
            Command::Jump { index: Some(2), entry: gone() },
            Command::Move { from: Some(2), to: Some(1), entry: gone(), after: Some("e-tr-1".into()) },
            Command::Move { from: Some(2), to: Some(1), entry: Some("e-tr-3".into()), after: gone() },
        ] {
            let what = format!("{c:?}");
            let calls = kodi.lock().unwrap().calls.len();
            d.run(c).await.unwrap();
            assert_eq!(kodi.lock().unwrap().calls.len(), calls, "nothing asked of Kodi: {what}");
            assert_eq!(d.queue.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["tr-1", "tr-2", "tr-3"], "{what}");
            assert_eq!(d.report().queue.map(|q| q.len()), Some(3), "told whole: {what}");
            assert_eq!(d.report().queue, None, "once: {what}");
        }
    }

    #[tokio::test]
    async fn cratarrs_commands_play_on_kodi_and_its_state_comes_back() {
        let (url, kodi) = fake().await;
        let cfg = KodiConfig { name: "Bedroom".into(), url: format!("{url}/jsonrpc"), stream_from: "http://192.168.1.5:8081".into(), ..KodiConfig::default() };
        let served = server();
        let mut d = Driver::new(&cfg, Vec::new(), served.accounts.clone());
        d.run(Command::play(vec![t("tr-1"), t("tr-2"), t("tr-3")], 1, 0)).await.unwrap();
        assert_eq!(kodi.lock().unwrap().playlist.iter().map(|f| unsigned(&served, f)).collect::<Vec<_>>(), vec![
            "http://192.168.1.5:8081/api/file/cratarr/tr-1",
            "http://192.168.1.5:8081/api/file/cratarr/tr-2",
            "http://192.168.1.5:8081/api/file/cratarr/tr-3",
        ]);
        d.now = d.read().await.unwrap();
        let r = d.report();
        assert_eq!((r.index, r.entry.as_deref(), r.playing, r.position_ms, r.duration_ms, r.volume), (1, Some("e-tr-2"), true, 62_500, Some(240_000), 80));
        assert_eq!(r.queue.map(|q| q.len()), Some(3), "the queue goes with the first report after a change");
        assert_eq!(d.report().queue, None);

        // Edits by entry: one after the playing track, the last to the front, the first out.
        d.run(Command::Add { from: Default::default(), tracks: vec![t("tr-9")], at: None, after: Some("e-tr-2".into()), how: None, now: false }).await.unwrap();
        d.run(Command::Move { from: None, to: None, entry: Some("e-tr-3".into()), after: Some(String::new()) }).await.unwrap();
        d.run(Command::Remove { index: None, entry: Some("e-tr-1".into()), then: Default::default() }).await.unwrap();
        let files: Vec<String> = kodi.lock().unwrap().playlist.iter().map(|f| unsigned(&served, f).rsplit('/').next().unwrap().to_string()).collect();
        assert_eq!(files, vec!["tr-3", "tr-2", "tr-9"]);
        assert_eq!(d.queue.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["tr-3", "tr-2", "tr-9"]);

        d.run(Command::Pause).await.unwrap();
        d.run(Command::Seek { position_ms: Some(90_000), percent: None, by_ms: None, wind: false }).await.unwrap();
        let calls = kodi.lock().unwrap().calls.clone();
        let seek = calls.iter().rev().find(|(m, _)| m == "Player.Seek").unwrap();
        assert_eq!(seek.1["value"]["time"], json!({ "hours": 0, "minutes": 1, "seconds": 30, "milliseconds": 0 }));
        assert!(calls.iter().any(|(m, p)| m == "Player.PlayPause" && p["play"] == json!(false)));

        // Kodi playing something of its own (a film): nothing of Cratarr's plays.
        kodi.lock().unwrap().playlist[0] = "smb://films/x.mkv".into();
        kodi.lock().unwrap().position = 0;
        d.now = d.read().await.unwrap();
        assert_eq!((d.now.ours, d.report().index), (false, -1));

        // Into a group: its own music stops, the group's sound plays.
        d.run(Command::Group { leader: Some("Salon tablet".into()), host: None, port: 1704, buffer_ms: 1000, secret: String::new() }).await.unwrap();
        let k = kodi.lock().unwrap();
        assert!(k.playlist.is_empty());
        let open = k.calls.iter().rev().find(|(m, _)| m == "Player.Open").unwrap();
        assert_eq!(unsigned(&served, open.1["item"]["file"].as_str().unwrap()), "http://192.168.1.5:8081/api/groups/Salon%20tablet/listen.wav?player=Bedroom");
    }

    /// Repeat on a Kodi is Cratarr's (MORE-8): the round waits on Kodi's own playlist one ahead, and once it plays, the one played goes
    /// from it, so it never grows; Kodi's own repeat is off, and one set on Kodi itself (the wake-up music's) is taken as Cratarr's.
    /// Off takes the round ahead out. Red first: Kodi's own repeat, which no queue shows.
    #[tokio::test]
    async fn repeat_on_a_kodi_goes_round_by_cratarrs_queue() {
        use cratarr_base::app::queue_base::Repeat;
        let (mut d, kodi, served) = bedroom().await;
        let on_kodi = || kodi.lock().unwrap().playlist.iter().map(|f| unsigned(&served, f).rsplit('/').next().unwrap().to_string()).collect::<Vec<_>>().join(" ");
        async fn read(d: &mut Driver) -> cratarr_playing::app::playon::Report {
            d.now = d.read().await.unwrap();
            d.keep_round().await.unwrap();
            while d.filling() {
                d.fill_step(usize::MAX).await.unwrap();
            }
            d.report()
        }
        d.run(Command::play(vec![t("tr-1"), t("tr-2")], 1, 0)).await.unwrap();
        kodi.lock().unwrap().repeat = Some("all".into());
        let r = read(&mut d).await;
        assert_eq!((r.repeat, kodi.lock().unwrap().repeat.as_deref()), (Some(Repeat::All), Some("off")), "asked on Kodi, kept by Cratarr");
        assert_eq!((on_kodi().as_str(), r.index), ("tr-1 tr-2 tr-1 tr-2", 1));
        // The round begins, as Kodi goes on by itself: the one played makes way, and the next waits.
        d.run(Command::Next).await.unwrap();
        let r = read(&mut d).await;
        let queue = r.queue.expect("told");
        let waits = queue.iter().filter(|t| t.lane == Some(cratarr_rules::QueueLane::Repeat)).count();
        assert_eq!((on_kodi().as_str(), r.index, queue.len(), waits), ("tr-1 tr-2 tr-1 tr-2", 0, 4, 2), "as long as it was");
        // Previous on the first: the last (its track a minute in, so back to its start first).
        d.now.position_ms = 1_000;
        d.run(Command::Previous).await.unwrap();
        assert_eq!(read(&mut d).await.index, 1);
        d.run(Command::Repeat { mode: Repeat::Off }).await.unwrap();
        let r = read(&mut d).await;
        assert_eq!((on_kodi().as_str(), r.repeat), ("tr-1 tr-2", Some(Repeat::Off)));
    }

    /// Previous or Next held (decision 0074): nothing winds on a Kodi, so the press is the plain skip it would be, once, as a
    /// player whose hold is off does.
    #[tokio::test]
    async fn a_hold_on_a_kodi_is_the_plain_skip() {
        let (mut d, kodi, _) = bedroom().await;
        d.run(Command::play(vec![t("tr-1"), t("tr-2"), t("tr-3")], 1, 0)).await.unwrap();
        d.now = d.read().await.unwrap();
        // Less than five seconds in: Previous is the track before.
        d.now.position_ms = 1_000;
        for (dir, to) in [("forward", "next"), ("back", "previous")] {
            kodi.lock().unwrap().calls.clear();
            for phase in ["start", "stop"] {
                d.run(Command::Wind { dir: dir.into(), phase: phase.into() }).await.unwrap();
            }
            let gone: Vec<Value> = kodi.lock().unwrap().calls.iter().filter(|(m, _)| m == "Player.GoTo").map(|(_, p)| p["to"].clone()).collect();
            assert_eq!(gone, [json!(to)], "{dir} held: one skip, at the press");
        }
    }

    #[tokio::test]
    async fn a_long_queue_plays_at_once_and_the_rest_follows() {
        let (mut d, kodi, served) = bedroom().await;
        d.run(Command::play((0..472).map(|i| t(&format!("tr-{i}"))).collect(), 100, 0)).await.unwrap();
        {
            // Up to a few past the track it starts with, in chunks, then it plays.
            let k = kodi.lock().unwrap();
            let adds: Vec<usize> = k.calls.iter().filter(|(m, _)| m == "Playlist.Add").map(|(_, p)| p["item"].as_array().unwrap().len()).collect();
            assert_eq!((adds, k.playlist.len(), k.position), (vec![50, 50, 4], 104, 100));
        }
        d.now = d.read().await.unwrap();
        assert_eq!((d.now.ours, d.now.index), (true, 100));
        assert!(d.filling());

        // Past what Kodi holds, an added track waits for the fill; new upcoming tracks replace what it held after the
        // playing one.
        d.run(Command::Add { from: Default::default(), tracks: vec![t("tr-new")], at: None, after: Some("e-tr-200".into()), how: None, now: false }).await.unwrap();
        assert!(!kodi.lock().unwrap().calls.iter().any(|(m, _)| m == "Playlist.Insert"));
        d.run(Command::Upcoming { tracks: (0..60).map(|i| t(&format!("up-{i}"))).collect(), shuffled: None }).await.unwrap();
        assert_eq!((d.queue.len(), kodi.lock().unwrap().playlist.len()), (161, 101));

        // The fill, a chunk at a time between the reads: Kodi's playlist is the queue.
        while d.filling() {
            d.fill_step(usize::MAX).await.unwrap();
        }
        let files: Vec<String> = kodi.lock().unwrap().playlist.iter().map(|f| unsigned(&served, f).rsplit('/').next().unwrap().to_string()).collect();
        assert_eq!(files, d.queue.iter().map(|t| t.id.clone()).collect::<Vec<_>>());
        assert_eq!(&files[99..102], ["tr-99", "tr-100", "up-0"]);
    }

    /// Against a real Kodi, muted throughout (`cargo test -- --ignored real_kodi`, with KODI_URL, KODI_USER, KODI_PASS,
    /// STREAM_FROM and TRACKS, a comma-separated list of Cratarr's track ids, in the environment).
    #[tokio::test]
    #[ignore = "not a test: needs a real Kodi (KODI_URL and the rest), run by hand"]
    async fn real_kodi() {
        let env = |k: &str| std::env::var(k).unwrap_or_default();
        let cfg = KodiConfig { name: "Test".into(), url: env("KODI_URL"), user: env("KODI_USER"), password: env("KODI_PASS"), stream_from: env("STREAM_FROM"), owner: None };
        let served = server();
        let mut d = Driver::new(&cfg, Vec::new(), served.accounts.clone());
        let was = d.rpc.call("Application.GetProperties", json!({ "properties": ["muted", "volume"] })).await.unwrap();
        println!("kodi before: {was}");
        d.rpc.call("Application.SetMute", json!({ "mute": true })).await.unwrap();
        let tracks: Vec<QueueTrack> = env("TRACKS").split(',').map(t).collect();
        let step = |s: &str, d: &Driver| println!("{s}: ours {} index {} playing {} at {} ms of {:?}", d.now.ours, d.now.index, d.now.playing, d.now.position_ms, d.now.duration_ms);
        d.run(Command::play(tracks, 0, 30_000)).await.unwrap();
        tokio::time::sleep(Duration::from_secs(3)).await;
        d.now = d.read().await.unwrap();
        step("play from 30 s", &d);
        d.run(Command::Next).await.unwrap();
        tokio::time::sleep(Duration::from_secs(3)).await;
        d.now = d.read().await.unwrap();
        step("next", &d);
        d.run(Command::Seek { position_ms: Some(60_000), percent: None, by_ms: None, wind: false }).await.unwrap();
        tokio::time::sleep(Duration::from_secs(2)).await;
        d.now = d.read().await.unwrap();
        step("seek to 60 s", &d);
        d.run(Command::Pause).await.unwrap();
        tokio::time::sleep(Duration::from_secs(1)).await;
        d.now = d.read().await.unwrap();
        step("pause", &d);
        d.run(Command::Stop { moved_to: None, kept: false }).await.unwrap();
        tokio::time::sleep(Duration::from_secs(1)).await;
        d.now = d.read().await.unwrap();
        step("stop", &d);
        let muted = was.get("muted").and_then(Value::as_bool).unwrap_or(false);
        d.rpc.call("Application.SetMute", json!({ "mute": muted })).await.unwrap();
    }

    /// Play from: Kodi is told an address, so a queue's copy must be in it, and Kodi's own queue must still read as Cratarr's.
    #[tokio::test]
    async fn a_track_heard_from_a_copy_is_asked_of_it_and_stays_kodis_track() {
        let (url, kodi) = fake().await;
        let cfg = KodiConfig { name: "Bedroom".into(), url: format!("{url}/jsonrpc"), stream_from: "http://192.168.1.5:8081".into(), ..KodiConfig::default() };
        let served = server();
        let mut d = Driver::new(&cfg, Vec::new(), served.accounts.clone());
        let named = QueueTrack { from: Some("/media/in coming".into()), ..t("tr-1") };
        d.run(Command::play(vec![named, t("tr-2")], 0, 0)).await.unwrap();
        assert_eq!(kodi.lock().unwrap().playlist.iter().map(|f| unsigned(&served, f)).collect::<Vec<_>>(), vec!["http://192.168.1.5:8081/api/file/cratarr/tr-1?from=%2Fmedia%2Fin+coming", "http://192.168.1.5:8081/api/file/cratarr/tr-2"]);
        d.now = d.read().await.unwrap();
        assert_eq!(d.report().entry.as_deref(), Some("e-tr-1"), "the file Kodi plays is the queue's");
    }

    /// A link's signature leads its path (2026-12-03: Kodi's file checks drop a link's query): Kodi's playlist, signed so,
    /// still reads as the queue's.
    #[tokio::test]
    async fn a_playlist_signed_in_its_paths_reads_as_the_queues() {
        let (url, kodi) = fake().await;
        let cfg = KodiConfig { name: "Bedroom".into(), url, stream_from: "http://192.168.1.5:8081".into(), ..KodiConfig::default() };
        let mut d = Driver::new(&cfg, vec![t("tr-1"), QueueTrack { from: Some("/media/in coming".into()), ..t("tr-2") }], server().accounts.clone());
        {
            let mut k = kodi.lock().unwrap();
            let sig = "0".repeat(64);
            k.playlist = vec![
                format!("http://192.168.1.5:8081/s/1/{sig}/api/file/cratarr/tr-1"),
                format!("http://192.168.1.5:8081/s/1/{sig}/api/file/cratarr/tr-2?from=%2Fmedia%2Fin+coming"),
            ];
            k.position = 1;
            k.speed = 1.0;
        }
        d.now = d.read().await.unwrap();
        assert_eq!((d.now.ours, d.report().entry.as_deref()), (true, Some("e-tr-2")));
    }

    /// Kodi's playlist kept good after a restart (decision 0043: a link lasts a day; the links signed before it may be of
    /// another form): the queue's tracks signed anew in place, the nearest to play first; the one playing and Kodi's own as
    /// they were.
    #[tokio::test]
    async fn kodis_playlist_is_signed_anew_but_the_playing_track_and_kodis_own() {
        let (url, kodi) = fake().await;
        let cfg = KodiConfig { name: "Bedroom".into(), url, stream_from: "http://192.168.1.5:8081".into(), ..KodiConfig::default() };
        let queue = vec![t("tr-1"), t("tr-2"), t("tr-3"), t("tr-4")];
        let mut d = Driver::new(&cfg, queue.clone(), server().accounts.clone());
        let old = |id: &str| format!("http://192.168.1.5:8081/api/file/cratarr/{id}?exp=1&sig=a");
        {
            let mut k = kodi.lock().unwrap();
            k.playlist = vec![old("tr-1"), old("tr-2"), old("tr-3"), "smb://films/x.mkv".into()];
            k.position = 1;
            k.speed = 1.0;
        }
        d.now = d.read().await.unwrap();
        assert!(d.now.ours && d.renewing());
        assert!(!d.renew_step().await.unwrap(), "none left");
        let k = kodi.lock().unwrap();
        assert_eq!((k.playlist.len(), k.playlist[1].as_str(), k.playlist[3].as_str()), (4, old("tr-2").as_str(), "smb://films/x.mkv"));
        for p in [0, 2] {
            assert!(k.playlist[p] != old(&queue[p].id) && cratarr_accounts::serve::access::unsigned(&k.playlist[p]) == address(&cfg.stream_from, &queue[p]), "{p}: {}", k.playlist[p]);
        }
        let inserted: Vec<u64> = k.calls.iter().filter(|(m, _)| m == "Playlist.Insert").map(|(_, p)| p["position"].as_u64().unwrap()).collect();
        assert_eq!(inserted, [2, 0], "the nearest to play first");
    }

    /// A fresh driver (nothing held: a restart's) on a Kodi stuck on Cratarr's own run-out link stops it, and keeps Kodi's
    /// playlist; one on a live link of its own server's is left playing (2026-12-09: 1,755 refusals in a night).
    #[tokio::test]
    async fn a_kodi_stuck_on_a_run_out_link_is_stopped_its_playlist_kept() {
        let (url, kodi) = fake().await;
        let cfg = KodiConfig { name: "Lounge".into(), url, stream_from: "http://192.0.2.5:8099".into(), ..KodiConfig::default() };
        let mut d = Driver::new(&cfg, Vec::new(), server().accounts.clone());
        let dead = format!("{}/s/1/{}/api/file/cratarr/tr-1", cfg.stream_from, "0".repeat(64));
        let live = d.items(&[t("tr-2")])[0]["file"].as_str().expect("a signed address").to_string();
        {
            let mut k = kodi.lock().unwrap();
            (k.playlist, k.position, k.speed) = (vec![dead.clone(), live.clone()], 0, 1.0);
        }
        assert!(d.unstick().await.unwrap(), "stuck on its own run-out link: stopped");
        {
            let k = kodi.lock().unwrap();
            assert!(k.calls.iter().any(|(m, _)| m == "Player.Stop"), "{:?}", k.calls);
            assert_eq!(k.playlist, [dead.clone(), live.clone()], "Kodi's playlist kept");
        }
        assert!(d.queue.is_empty() && d.held == 0, "Cratarr's queue as it was");

        let mut k = kodi.lock().unwrap();
        (k.calls, k.position, k.speed) = (Vec::new(), 1, 1.0);
        drop(k);
        assert!(!d.unstick().await.unwrap(), "a live link plays on");
        assert!(!kodi.lock().unwrap().calls.iter().any(|(m, _)| m == "Player.Stop"));
    }
}
