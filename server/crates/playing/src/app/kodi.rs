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

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Weak;
use std::time::Duration;

use anyhow::{Context as _, Result, anyhow};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio_stream::StreamExt;

use cratarr_base::{app::playon_base::Command, app::playon_base::QueueTrack, app::playon_base::Sleep};
use super::{playon::PlayOn, playon::Report};
use cratarr_base::app::queue_base::Repeat;
use cratarr_base::app::playon_base::STOPPED_STUCK;

/// A Kodi to play on, as kept in `players.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(export))]
pub struct KodiConfig {
    /// Its name among the players ("Bedroom").
    pub name: String,
    /// Kodi's web server, e.g. `http://libreelec.local:8080`.
    pub url: String,
    #[serde(default)]
    pub user: String,
    /// Kept in `players.json` only; never shown (blank keeps it when saved).
    #[serde(default)]
    pub password: String,
    /// Cratarr's address as Kodi reaches it, e.g. `http://192.168.1.5:8081`: the tracks' addresses start with it.
    #[serde(default)]
    pub stream_from: String,
    /// The administrator who added it, whose device it is (decision 0051); none: from before, the first one's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
}

/// Kodi's music player and playlist.
const PLAYER: u64 = 0;
const PLAYLIST: u64 = 0;
/// How often Kodi is read while it plays, and while it does not.
const POLL_PLAYING: Duration = Duration::from_secs(1);
const POLL_IDLE: Duration = Duration::from_secs(4);
/// Out of reach this many reads in a row: offline.
const MISSES: u32 = 3;
/// A play waits for Kodi's playlist to hold its first track and this many after it; the rest is added this many at a
/// time (a single Playlist.Add of 472 took a Pi 3 longer than the usual 6 s), each allowed this long.
const AHEAD: usize = 3;
const CHUNK: usize = 50;
const FILL_TIMEOUT: Duration = Duration::from_secs(30);
/// An address in Kodi's playlist with less than this left of its link is signed anew; the playlist is looked at for those
/// this often (and this soon after a step that left some), this many at a time.
const RENEW_BEFORE: i64 = cratarr_accounts::serve::access::LINK_SECS / 2;
const RENEW_EVERY: Duration = Duration::from_secs(600);
const RENEW_SOON: Duration = Duration::from_secs(2);
/// How often the item Kodi plays is looked at for a run-out link of Cratarr's (`unstick`): a stuck Kodi asks every few
/// seconds, so within a minute.
const UNSTICK_EVERY: Duration = Duration::from_secs(60);
const RENEW_CHUNK: usize = 10;

/// Kodi's JSON-RPC.
pub struct Rpc {
    http: reqwest::Client,
    endpoint: String,
    user: String,
    password: String,
    id: AtomicU64,
}

impl Rpc {
    fn new(cfg: &KodiConfig) -> Self {
        let base = cfg.url.trim().trim_end_matches('/').trim_end_matches("/jsonrpc").to_string();
        Self {
            // Never a redirect (O1).
            http: cratarr_core::app::reach::lan_client().timeout(Duration::from_secs(6)).build().expect("a plain client builds"),
            endpoint: format!("{base}/jsonrpc"),
            user: cfg.user.clone(),
            password: cfg.password.clone(),
            id: AtomicU64::new(1),
        }
    }

    pub async fn call(&self, method: &str, params: Value) -> Result<Value> {
        self.call_for(method, params, None).await
    }

    /// A call allowed longer than the usual 6 s.
    async fn call_for(&self, method: &str, params: Value, timeout: Option<Duration>) -> Result<Value> {
        let id = self.id.fetch_add(1, Ordering::Relaxed);
        let mut req = self.http.post(&self.endpoint).json(&json!({ "jsonrpc": "2.0", "method": method, "params": params, "id": id }));
        if let Some(t) = timeout {
            req = req.timeout(t);
        }
        if !self.user.is_empty() {
            req = req.basic_auth(&self.user, Some(&self.password));
        }
        let resp = req.send().await.with_context(|| format!("Kodi at {}", self.endpoint))?;
        if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err(anyhow!("Kodi refused the user name or password"));
        }
        let body: Value = resp.error_for_status()?.json().await?;
        if let Some(e) = body.get("error") {
            return Err(anyhow!("Kodi: {method}: {}", e.get("message").and_then(Value::as_str).unwrap_or("error")));
        }
        Ok(body.get("result").cloned().unwrap_or(Value::Null))
    }
}

/// A track's address for Kodi, naming the copy it is heard from where it has one.
pub fn address(stream_from: &str, t: &QueueTrack) -> String {
    match reqwest::Url::parse(stream_from.trim()) {
        Ok(mut u) => {
            if let Ok(mut path) = u.path_segments_mut() {
                path.pop_if_empty().extend(["api", "file", t.source.as_str(), t.id.as_str()]);
            }
            if let Some(from) = &t.from {
                u.query_pairs_mut().append_pair("from", from);
            }
            u.to_string()
        }
        Err(_) => format!("{}/api/file/{}/{}", stream_from.trim_end_matches('/'), t.source, t.id),
    }
}

/// Which of Kodi's playlist's items to sign anew, the nearest to play first (after the one playing, then before it): those
/// that hold the queue's track at their place (`files` as Kodi holds them, `queue` the queue's addresses) and whose link
/// has less than [RENEW_BEFORE] left at `now`, or is no link of today's form, or whose signature the server no longer admits
/// (`holds` false: signed with a secret not kept, the audit's net). Never `playing` (Kodi cannot take it out while it plays),
/// never one of Kodi's own. Pure.
fn to_renew(files: &[String], queue: &[String], playing: Option<usize>, now: i64, holds: impl Fn(&str) -> bool) -> Vec<usize> {
    use cratarr_accounts::serve::access::link_expiry;
    use cratarr_accounts::serve::access::unsigned;
    let n = files.len().min(queue.len());
    let after = playing.map_or(0, |p| p + 1).min(n);
    (after..n)
        .chain(0..after)
        .filter(|&p| Some(p) != playing)
        .filter(|&p| unsigned(&files[p]) == unsigned(&queue[p]))
        .filter(|&p| link_expiry(&files[p]).is_none_or(|expires| expires - now < RENEW_BEFORE) || !holds(&files[p]))
        .collect()
}

/// Whether Kodi is stuck on `file`: Cratarr's own file (an address under `stream_from`'s `/api/file/`, signed or not) at a link
/// the server refuses at `now`: run out, of no form of today's, or signed with a secret not kept (`holds` false). Kodi asks
/// again every few seconds and never gets further (2026-12-09: 1,755 refusals in a night). Read from the address
/// alone, so it is known after a restart too, with no queue held. Never another server's file, nor one of Kodi's own. Pure.
fn stuck_on_own_link(file: &str, stream_from: &str, now: i64, holds: impl Fn(&str) -> bool) -> bool {
    use cratarr_accounts::serve::access::split_signed;
    let (Ok(f), Ok(server)) = (reqwest::Url::parse(file), reqwest::Url::parse(stream_from.trim())) else { return false };
    if f.origin() != server.origin() {
        return false;
    }
    // Its path from one slash (a server's address that ends in one gives two), its signed head taken off.
    let path = format!("/{}", f.path().trim_start_matches('/'));
    let signed = split_signed(&path);
    let plain = signed.map_or(path.as_str(), |(_, _, plain)| plain);
    if !plain.starts_with(&format!("{}/api/file/", server.path().trim_end_matches('/'))) {
        return false;
    }
    signed.is_none_or(|(expires, _, _)| expires <= now) || !holds(file)
}

/// What a command is on a Kodi, where nothing winds (decision 0074): Previous or Next held is the plain skip it would be, at
/// the press, as on a player whose hold is off; letting go is then nothing.
fn unwound(c: Command) -> Command {
    match c {
        Command::Wind { dir, phase } if phase != "stop" => {
            if dir == "forward" {
                Command::Next
            } else {
                Command::Previous
            }
        }
        c => c,
    }
}

/// A time as Kodi takes it.
fn kodi_time(ms: u64) -> Value {
    json!({ "hours": ms / 3_600_000, "minutes": ms / 60_000 % 60, "seconds": ms / 1000 % 60, "milliseconds": ms % 1000 })
}

/// Milliseconds from Kodi's time.
fn ms_of(t: &Value) -> u64 {
    let n = |k: &str| t.get(k).and_then(Value::as_u64).unwrap_or(0);
    ((n("hours") * 60 + n("minutes")) * 60 + n("seconds")) * 1000 + n("milliseconds")
}

/// What Kodi plays now, as read.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Now {
    /// Kodi's music player is on, with one of Cratarr's tracks of the queue at `index`.
    pub ours: bool,
    pub index: i64,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    volume: u8,
    /// Kodi's own repeat, by Kodi's word for it; Cratarr keeps it off (`keep_round`).
    repeat: Option<String>,
}

/// One Kodi, driven.
pub struct Driver {
    name: String,
    pub rpc: Rpc,
    stream_from: String,
    /// The queue as Cratarr told it; Kodi's playlist holds its first `held` tracks (all, once filled).
    pub queue: Vec<QueueTrack>,
    pub held: usize,
    /// When the next chunk is added (later after a failure).
    fill_at: tokio::time::Instant,
    /// The queue's version in the last command (reports say it).
    version: Option<u64>,
    /// The queue changed since a report took it.
    queue_changed: bool,
    /// The volume before a duck.
    unducked: Option<u8>,
    sleep: Option<Sleep>,
    /// The track the end-of-track timer waits for (its place when set).
    sleep_place: Option<i64>,
    /// When its playlist's addresses are next looked at for those to sign anew (soon after it connects: a restart's).
    renew_at: tokio::time::Instant,
    /// When the item it plays is next looked at for a run-out link of Cratarr's (`unstick`; soon after it connects).
    unstick_at: tokio::time::Instant,
    pub now: Now,
    /// Repeat, Cratarr's own (MORE-8): the round waits on Kodi's playlist one ahead.
    pub repeat: Repeat,
    /// One of the queue's own tracks moved, came or went since the round ahead was looked at.
    own_changed: bool,
    /// The group it follows, by its leader; `None` alone.
    following: Option<String>,
    /// When it last opened its group's sound (opened again when Kodi stopped it).
    opened: Option<std::time::Instant>,
    /// Cratarr's server, its Play On's: it signs each address Kodi is handed (decision 0043: Kodi sends no sign-in).
    accounts: std::sync::Arc<cratarr_accounts::serve::accounts::Accounts>,
}

impl Driver {
    pub fn new(cfg: &KodiConfig, queue: Vec<QueueTrack>, accounts: std::sync::Arc<cratarr_accounts::serve::accounts::Accounts>) -> Self {
        Self {
            name: cfg.name.clone(),
            rpc: Rpc::new(cfg),
            stream_from: cfg.stream_from.clone(),
            held: queue.len(),
            queue,
            fill_at: tokio::time::Instant::now(),
            version: None,
            queue_changed: false,
            unducked: None,
            sleep: None,
            sleep_place: None,
            renew_at: tokio::time::Instant::now() + RENEW_SOON,
            unstick_at: tokio::time::Instant::now() + RENEW_SOON,
            now: Now { index: -1, ..Now::default() },
            repeat: Repeat::Off,
            own_changed: false,
            following: None,
            opened: None,
            accounts,
        }
    }

    /// Back after its music was handed away (`PlayOn::moved_unheard`): Cratarr's queue for it is empty, and what it plays is known as
    /// Cratarr's by the tracks that moved. It holds them only where it plays one of them; its report then has it stopped.
    async fn take_up(&mut self, moved: Vec<QueueTrack>) -> Result<()> {
        if !self.queue.is_empty() || moved.is_empty() {
            return Ok(());
        }
        (self.held, self.queue) = (moved.len(), moved);
        self.now = self.read().await?;
        if !self.now.ours {
            self.queue.clear();
            self.held = 0;
        }
        Ok(())
    }

    /// Its group's sound, for Kodi to open.
    fn listen_address(&self, leader: &str) -> String {
        let mut u = reqwest::Url::parse(self.stream_from.trim()).unwrap_or_else(|_| reqwest::Url::parse("http://localhost").expect("a plain address"));
        if let Ok(mut path) = u.path_segments_mut() {
            path.pop_if_empty().extend(["api", "groups", leader, "listen.wav"]);
        }
        u.query_pairs_mut().append_pair("player", &self.name);
        u.to_string()
    }

    /// Follows `leader`'s group: its own music stops (a follower keeps no queue), the group's sound plays.
    async fn follow(&mut self, leader: &str) -> Result<()> {
        let _ = self.rpc.call("Player.Stop", json!({ "playerid": PLAYER })).await;
        self.rpc.call("Playlist.Clear", json!({ "playlistid": PLAYLIST })).await?;
        self.queue.clear();
        self.held = 0;
        self.queue_changed = true;
        self.following = Some(leader.to_string());
        self.open_group().await
    }

    async fn open_group(&mut self) -> Result<()> {
        let Some(leader) = self.following.clone() else { return Ok(()) };
        self.opened = Some(std::time::Instant::now());
        // Signed: Kodi sends no sign-in (decision 0043).
        let file = cratarr_accounts::serve::access::signed(&self.accounts, &self.listen_address(&leader));
        self.rpc.call("Player.Open", json!({ "item": { "file": file } })).await.map(|_| ())
    }

    /// Following: how far out of line Kodi plays (from its time in the group's sound), and the skip or pad it needs.
    async fn keep_in_line(&mut self) {
        let (Some(snap), Some(_)) = (crate::snapcast::Snapcast::instance(), self.following.as_ref()) else { return };
        let Some(listener) = snap.listener(&self.name) else { return };
        let before = snap.now();
        let Ok(p) = self.rpc.call("Player.GetProperties", json!({ "playerid": PLAYER, "properties": ["time", "speed"] })).await else { return };
        let after = snap.now();
        if p.get("speed").and_then(Value::as_f64).unwrap_or(0.0) <= 0.0 {
            return;
        }
        // What Kodi plays at the read's middle.
        let Some(ms) = p.get("time").map(ms_of) else { return };
        if let Some((ms, late)) = listener.heard(ms as f64, (before + after) / 2, snap.buffer_ms()) {
            tracing::info!(target: "syncplay", player = self.name.as_str(), ms, late, "put back in step");
        }
        if let Some(d) = listener.drift() {
            tracing::info!(target: "syncplay", player = self.name.as_str(), median_ms = d.median_ms, min_ms = d.min_ms, max_ms = d.max_ms, readings = d.readings, corrections = d.corrections, "drift");
        }
    }
    fn place_of(&mut self, entry: Option<&str>, place: Option<usize>) -> Option<usize> {
        match entry {
            Some(e) => self.held_at(e),
            None => place.filter(|p| *p < self.queue.len()),
        }
    }

    /// The place of an entry; one not held is told: this queue and Cratarr's differ, so the next report carries it whole.
    fn held_at(&mut self, entry: &str) -> Option<usize> {
        let at = self.queue.iter().position(|t| t.entry == entry);
        self.queue_changed |= at.is_none();
        at
    }

    pub fn items(&self, tracks: &[QueueTrack]) -> Value {
        Value::Array(tracks.iter().map(|t| json!({ "file": cratarr_accounts::serve::access::signed(&self.accounts, &address(&self.stream_from, t)) })).collect())
    }

    /// Whether Kodi's playlist still lacks some of the queue.
    pub fn filling(&self) -> bool {
        self.held < self.queue.len()
    }

    /// Whether its playlist's addresses are kept good now: it holds some of the queue, filled, and follows no group.
    pub fn renewing(&self) -> bool {
        self.held > 0 && !self.filling() && self.following.is_none()
    }

    /// One step of keeping Kodi's playlist good (`to_renew`): up to [RENEW_CHUNK] of its addresses signed anew in place,
    /// each put in ahead of the old one before that goes, so a failed call loses no track. Whether more are left.
    pub async fn renew_step(&mut self) -> Result<bool> {
        let held = self.rpc.call("Playlist.GetItems", json!({ "playlistid": PLAYLIST, "properties": ["file"] })).await?;
        let files: Vec<String> =
            held.get("items").and_then(Value::as_array).into_iter().flatten().map(|i| i.get("file").and_then(Value::as_str).unwrap_or_default().to_string()).collect();
        let queue: Vec<String> = self.queue.iter().take(self.held).map(|t| address(&self.stream_from, t)).collect();
        let playing = if self.now.ours { usize::try_from(self.now.index).ok() } else { None };
        // The secret unread: every link taken as holding (signing anew would give unsigned links, which open nothing more).
        // Read off the async worker, as every store is (0.18's guard: `store_on_worker`).
        let accounts = self.accounts.clone();
        let secret = tokio::task::spawn_blocking(move || accounts.sessions.link_secret().ok()).await.ok().flatten();
        let now = cratarr_core::serve::now();
        let due = to_renew(&files, &queue, playing, now, |f| secret.as_deref().is_none_or(|s| cratarr_accounts::serve::access::link_holds(s, f, now)));
        let mut fresh = false;
        for &p in due.iter().take(RENEW_CHUNK) {
            let file = cratarr_accounts::serve::access::signed(&self.accounts, &queue[p]);
            fresh = cratarr_accounts::serve::access::link_expiry(&file).is_some();
            self.rpc.call("Playlist.Insert", json!({ "playlistid": PLAYLIST, "position": p, "item": { "file": file } })).await?;
            self.rpc.call("Playlist.Remove", json!({ "playlistid": PLAYLIST, "position": p + 1 })).await?;
        }
        // Only while signing works: else every step would find the same ones due.
        Ok(fresh && due.len() > RENEW_CHUNK)
    }

    /// Kodi stuck on Cratarr's own run-out link (`stuck_on_own_link`), read from the item it plays, whatever Cratarr holds (none
    /// after a restart): stopped, Kodi's playlist and Cratarr's queue kept, so the next play is signed anew. Whether it stopped.
    pub async fn unstick(&mut self) -> Result<bool> {
        let item = self.rpc.call("Player.GetItem", json!({ "playerid": PLAYER, "properties": ["file"] })).await?;
        let file = item.pointer("/item/file").and_then(Value::as_str).unwrap_or_default().to_string();
        // Read off the async worker, as every store is (renew_step's).
        let accounts = self.accounts.clone();
        let secret = tokio::task::spawn_blocking(move || accounts.sessions.link_secret().ok()).await.ok().flatten();
        let now = cratarr_core::serve::now();
        let holds = |f: &str| secret.as_deref().is_none_or(|s| cratarr_accounts::serve::access::link_holds(s, f, now));
        if !stuck_on_own_link(&file, &self.stream_from, now, holds) {
            return Ok(false);
        }
        self.rpc.call("Player.Stop", json!({ "playerid": PLAYER })).await?;
        Ok(true)
    }

    /// The fill's turn (`drive`'s, at `fill_at` while `filling`): the next chunk; failed, tried again in 10 s.
    async fn fill_due(&mut self) {
        if let Err(e) = self.fill_step(usize::MAX).await {
            let error = format!("{e:#}");
            tracing::warn!(target: "playon", player = self.name.as_str(), error, "cannot fill its playlist");
            self.fill_at = tokio::time::Instant::now() + Duration::from_secs(10);
        }
    }

    /// The renewal's turn (`drive`'s, at `renew_at` while `renewing`): one step, the next soon while more are left.
    async fn renew_due(&mut self) {
        let next = match self.renew_step().await {
            Ok(true) => RENEW_SOON,
            Ok(false) => RENEW_EVERY,
            Err(e) => {
                let error = format!("{e:#}");
                tracing::warn!(target: "playon", player = self.name.as_str(), error, "cannot sign its playlist's addresses anew");
                RENEW_EVERY
            }
        };
        self.renew_at = tokio::time::Instant::now() + next;
    }

    /// The look for a stuck Kodi (`drive`'s, at `unstick_at` while it follows no group): stopped, it is logged in the words
    /// Health reads ([STOPPED_STUCK]). Nothing playing is no item: Kodi answers with an error, which says nothing here.
    async fn unstick_due(&mut self) {
        if let Ok(true) = self.unstick().await {
            tracing::warn!(target: "playon", player = self.name.as_str(), "{STOPPED_STUCK}");
        }
        self.unstick_at = tokio::time::Instant::now() + UNSTICK_EVERY;
    }

    /// The next chunk of the queue onto Kodi's playlist, no further than its first `n` tracks.
    pub async fn fill_step(&mut self, n: usize) -> Result<()> {
        let to = n.min(self.queue.len()).min(self.held + CHUNK);
        if to <= self.held {
            return Ok(());
        }
        let items = self.items(&self.queue[self.held..to]);
        self.rpc.call_for("Playlist.Add", json!({ "playlistid": PLAYLIST, "item": items }), Some(FILL_TIMEOUT)).await?;
        self.held = to;
        Ok(())
    }

    /// Kodi's playlist holding at least the queue's first `n` tracks (all, if fewer): what a command needs there.
    async fn fill_to(&mut self, n: usize) -> Result<()> {
        while self.held < n.min(self.queue.len()) {
            self.fill_step(n).await?;
        }
        Ok(())
    }

    async fn pause(&self, play: Value) -> Result<()> {
        self.rpc.call("Player.PlayPause", json!({ "playerid": PLAYER, "play": play })).await.map(|_| ())
    }

    /// A command as it came in: run, a failure said in the log; the version it names is the one reported from here.
    async fn told(&mut self, v: Value) {
        if let Some(ver) = v.get("version").and_then(Value::as_u64) {
            self.version = Some(ver);
        }
        match serde_json::from_value::<Command>(v) {
            Ok(c) => {
                if let Err(e) = self.run(c).await {
                    let error = format!("{e:#}");
                    tracing::warn!(target: "playon", player = self.name.as_str(), error, "command failed");
                }
            }
            Err(e) => {
                let error = e.to_string();
                tracing::debug!(target: "playon", player = self.name.as_str(), error, "command not understood");
            }
        }
    }

    /// Cratarr's command, on Kodi.
    #[expect(clippy::too_many_lines, clippy::excessive_nesting, reason = "over the limit when it was set (decision 0117)")]
    pub async fn run(&mut self, c: Command) -> Result<()> {
        match unwound(c) {
            Command::Play { tracks, index, position_ms, paused, .. } => {
                let tracks = tracks.unwrap_or_default();
                // Told whole either way: Cratarr hears what is held where a play did not start.
                self.queue_changed = true;
                if tracks.is_empty() {
                    tracing::warn!(target: "playon", player = self.name.as_str(), why = "it has no tracks", "play did not start");
                    return Ok(());
                }
                self.rpc.call("Playlist.Clear", json!({ "playlistid": PLAYLIST })).await?;
                self.queue = tracks;
                self.held = 0;
                let at = index.min(self.queue.len() - 1);
                // It plays once its track and a few after it are in; the rest follows between the reads.
                self.fill_to(at + 1 + AHEAD).await?;
                self.rpc.call("Player.Open", json!({ "item": { "playlistid": PLAYLIST, "position": at } })).await?;
                if position_ms > 1000 {
                    // Kodi takes a seek once the track has started.
                    for _ in 0..10 {
                        tokio::time::sleep(Duration::from_millis(300)).await;
                        if self.seek(position_ms).await.is_ok() {
                            break;
                        }
                    }
                }
                if paused {
                    self.pause(json!(false)).await?;
                }
            }
            Command::Add { tracks, at, after, now, .. } => {
                let first = tracks.first().map(|t| t.entry.clone());
                let place = match after.as_deref() {
                    Some("") => Some(0),
                    Some(e) => self.queue.iter().position(|t| t.entry == e).map(|p| p + 1),
                    None => None,
                }
                .or(at)
                .unwrap_or(self.queue.len())
                .min(self.queue.len());
                // Into what Kodi holds; at or past its end, the fill adds them in their turn.
                if place < self.held {
                    for (i, t) in tracks.iter().enumerate() {
                        let item = json!({ "file": cratarr_accounts::serve::access::signed(&self.accounts, &address(&self.stream_from, t)) });
                        self.rpc.call("Playlist.Insert", json!({ "playlistid": PLAYLIST, "position": place + i, "item": item })).await?;
                        self.held += 1;
                    }
                }
                self.own_changed |= tracks.iter().any(|t| t.lane.is_none());
                self.queue.splice(place..place, tracks);
                self.queue_changed = true;
                // Played at once: on to the first added, as a tap in the queue goes.
                if now && let Some(entry) = first {
                    return Box::pin(self.run(Command::Jump { index: None, entry: Some(entry) })).await;
                }
            }
            Command::Remove { index, entry, .. } => {
                if let Some(p) = self.place_of(entry.as_deref(), index) {
                    if p < self.held {
                        // Kodi keeps the playing track: past it first. With none to go to, it leaves the playlist and plays that track on:
                        // stopped.
                        if self.now.ours && self.now.index == p as i64 {
                            self.fill_to(p + 2).await?;
                            let _ = self.rpc.call("Player.GoTo", json!({ "playerid": PLAYER, "to": "next" })).await;
                            if p + 1 == self.queue.len() {
                                self.rpc.call("Player.Stop", json!({ "playerid": PLAYER })).await?;
                            }
                        }
                        self.rpc.call("Playlist.Remove", json!({ "playlistid": PLAYLIST, "position": p })).await?;
                        self.held -= 1;
                    }
                    self.own_changed |= self.queue.remove(p).lane.is_none();
                    self.queue_changed = true;
                }
            }
            Command::Move { from, to, entry, after } => {
                let Some(from) = self.place_of(entry.as_deref(), from) else { return Ok(()) };
                let to = match after.as_deref() {
                    Some("") => Some(0),
                    Some(e) => self.held_at(e).map(|a| if a > from { a } else { a + 1 }),
                    None => to,
                };
                let Some(to) = to.filter(|t| *t < self.queue.len() && *t != from) else { return Ok(()) };
                self.fill_to(from.max(to) + 1).await?;
                // One place at a time (Kodi swaps; it does not move).
                let (mut at, step): (usize, isize) = (from, if to > from { 1 } else { -1 });
                while at != to {
                    let next = (at as isize + step) as usize;
                    self.rpc.call("Playlist.Swap", json!({ "playlistid": PLAYLIST, "position1": at, "position2": next })).await?;
                    self.queue.swap(at, next);
                    at = next;
                }
                self.own_changed |= self.queue[to].lane.is_none();
                self.queue_changed = true;
            }
            Command::Upcoming { tracks, .. } => {
                let keep = if self.now.ours { (self.now.index + 1).max(0) as usize } else { 0 }.min(self.queue.len());
                for p in (keep..self.held).rev() {
                    self.rpc.call("Playlist.Remove", json!({ "playlistid": PLAYLIST, "position": p })).await?;
                    self.held = p;
                }
                // The new ones follow between the reads.
                self.queue.truncate(keep);
                self.queue.extend(tracks);
                self.queue_changed = true;
            }
            Command::Jump { index, entry } => {
                if let Some(p) = self.place_of(entry.as_deref(), index) {
                    self.fill_to(p + 1 + AHEAD).await?;
                    if self.now.ours {
                        self.rpc.call("Player.GoTo", json!({ "playerid": PLAYER, "to": p })).await?;
                        self.pause(json!(true)).await?;
                    } else {
                        self.rpc.call("Player.Open", json!({ "item": { "playlistid": PLAYLIST, "position": p } })).await?;
                    }
                }
            }
            Command::Pause => self.pause(json!(false)).await?,
            Command::Resume => {
                if self.now.ours {
                    self.pause(json!(true)).await?;
                } else if !self.queue.is_empty() {
                    // Stopped, or Kodi played something else meanwhile: the queue again, where it was.
                    let at = usize::try_from(self.now.index).unwrap_or(0).min(self.queue.len() - 1);
                    self.fill_to(at + 1 + AHEAD).await?;
                    self.rpc.call("Player.Open", json!({ "item": { "playlistid": PLAYLIST, "position": at } })).await?;
                }
            }
            // Kodi has no ramp: every toggle is plain there (SCENARIOS-PLAIN P1).
            Command::Toggle { .. } => {
                if self.now.ours {
                    self.pause(json!("toggle")).await?;
                } else {
                    return Box::pin(self.run(Command::Resume)).await;
                }
            }
            // Its music went elsewhere while it was away: silent, its queue kept to go on with. Read first, as it may be the first
            // thing this driver is told, and a film of Kodi's own is never paused.
            Command::Stop { kept: true, .. } => {
                self.now = self.read().await?;
                if self.now.ours {
                    self.pause(json!(false)).await?;
                }
                self.queue_changed = true;
            }
            Command::Stop { .. } => {
                let _ = self.rpc.call("Player.Stop", json!({ "playerid": PLAYER })).await;
                self.rpc.call("Playlist.Clear", json!({ "playlistid": PLAYLIST })).await?;
                self.queue.clear();
                self.held = 0;
                self.queue_changed = true;
            }
            Command::Next => {
                if self.now.ours {
                    self.fill_to(usize::try_from(self.now.index + 2).unwrap_or(0)).await?;
                }
                self.rpc.call("Player.GoTo", json!({ "playerid": PLAYER, "to": "next" })).await?;
            }
            Command::Previous => {
                // As a player does: back to the start after a few seconds in, else the track before.
                let lanes: Vec<cratarr_rules::Lane> = self.queue.iter().map(|t| t.lane.map_or(cratarr_rules::Lane::Own, Into::into)).collect();
                let last = usize::try_from(self.now.index).ok().filter(|_| self.repeat == Repeat::All).and_then(|i| cratarr_rules::repeat::repeat_previous(&lanes, i));
                if self.now.position_ms > 5_000 {
                    self.seek(0).await?;
                } else if let Some(last) = last {
                    self.fill_to(last + 1 + AHEAD).await?;
                    self.rpc.call("Player.GoTo", json!({ "playerid": PLAYER, "to": last })).await?;
                } else {
                    self.rpc.call("Player.GoTo", json!({ "playerid": PLAYER, "to": "previous" })).await?;
                }
            }
            Command::Seek { position_ms: Some(ms), .. } => self.seek(ms).await?,
            Command::Volume { level } => {
                let level = level.min(100);
                if self.unducked.is_some() {
                    self.unducked = Some(level);
                } else {
                    self.rpc.call("Application.SetVolume", json!({ "volume": level })).await?;
                }
            }
            Command::Duck => {
                if self.unducked.is_none() {
                    self.unducked = Some(self.now.volume);
                    let quiet = (f32::from(self.now.volume) * 0.25) as u8;
                    self.rpc.call("Application.SetVolume", json!({ "volume": quiet })).await?;
                }
            }
            Command::Unduck => {
                if let Some(v) = self.unducked.take() {
                    self.rpc.call("Application.SetVolume", json!({ "volume": v })).await?;
                }
            }
            Command::Repeat { mode } => {
                // The round is the next read's (`keep_round`).
                self.repeat = mode;
            }
            // A group (decision 0037, amended): a Kodi follows, never leads.
            Command::Group { leader, .. } => match leader {
                Some(l) if l != self.name => {
                    if self.following.as_deref() != Some(l.as_str()) {
                        self.follow(&l).await?;
                    }
                }
                _ => {
                    if self.following.take().is_some() {
                        let _ = self.rpc.call("Player.Stop", json!({ "playerid": PLAYER })).await;
                        let _ = self.rpc.call("Application.SetMute", json!({ "mute": false })).await;
                    }
                }
            },
            Command::Sleep { at_ms, end_of_track } => {
                self.sleep = (at_ms.is_some() || end_of_track).then_some(Sleep { at_ms, end_of_track });
                self.sleep_place = end_of_track.then_some(self.now.index);
            }
            // Not Kodi's: Radio and Autoplay (the app's), measurements, a hold let go; handled at Cratarr: the rest.
            _ => {}
        }
        Ok(())
    }

    async fn seek(&self, ms: u64) -> Result<()> {
        self.rpc.call("Player.Seek", json!({ "playerid": PLAYER, "value": { "time": kodi_time(ms) } })).await.map(|_| ())
    }

    /// What Kodi plays now.
    pub async fn read(&self) -> Result<Now> {
        let volume = self
            .rpc
            .call("Application.GetProperties", json!({ "properties": ["volume"] }))
            .await?
            .get("volume")
            .and_then(Value::as_u64)
            .unwrap_or(100)
            .min(100) as u8;
        let players = self.rpc.call("Player.GetActivePlayers", json!({})).await?;
        let music = players.as_array().into_iter().flatten().any(|p| p.get("playerid").and_then(Value::as_u64) == Some(PLAYER));
        let mut now = Now { index: -1, volume, ..Now::default() };
        if !music {
            return Ok(now);
        }
        let p = self
            .rpc
            .call("Player.GetProperties", json!({ "playerid": PLAYER, "properties": ["position", "time", "totaltime", "speed", "repeat"] }))
            .await?;
        let item = self.rpc.call("Player.GetItem", json!({ "playerid": PLAYER, "properties": ["file"] })).await?;
        let file = item.pointer("/item/file").and_then(Value::as_str).unwrap_or_default();
        if self.following.is_some() {
            now.playing = file.contains("/listen.wav");
            return Ok(now);
        }
        let index = p.get("position").and_then(Value::as_i64).unwrap_or(-1);
        // Its address unsigned: the signature (decision 0043) differs each time one is handed out.
        use cratarr_accounts::serve::access::unsigned;
        let ours = usize::try_from(index).ok().and_then(|i| self.queue.get(i)).is_some_and(|t| unsigned(&address(&self.stream_from, t)) == unsigned(file));
        if !ours {
            return Ok(now);
        }
        now.ours = true;
        now.index = index;
        now.playing = p.get("speed").and_then(Value::as_f64).unwrap_or(0.0) > 0.0;
        now.position_ms = p.get("time").map(ms_of).unwrap_or(0);
        now.duration_ms = p.get("totaltime").map(ms_of).filter(|d| *d > 0);
        now.repeat = p.get("repeat").and_then(Value::as_str).filter(|r| *r != "off").map(str::to_string);
        Ok(now)
    }

    /// Repeat's round (MORE-8), looked at with each read of what plays: the round ahead put on Kodi's playlist, and the round played off
    /// it once the next one plays. Kodi's own repeat is off, which would loop the round with it; `all` set on Kodi itself (its remote, a
    /// Home Assistant automation) is taken as Cratarr's.
    pub async fn keep_round(&mut self) -> Result<()> {
        if !self.now.ours || self.following.is_some() {
            return Ok(());
        }
        if let Some(own) = self.now.repeat.take() {
            self.rpc.call("Player.SetRepeat", json!({ "playerid": PLAYER, "repeat": "off" })).await?;
            if own == "all" {
                self.repeat = Repeat::All;
            }
        }
        let Ok(at) = usize::try_from(self.now.index) else { return Ok(()) };
        let changed = std::mem::take(&mut self.own_changed);
        let Some((queue, to)) = super::queue::rounded(&self.queue, at, self.repeat == Repeat::All, changed) else { return Ok(()) };
        // What is no longer in it, from the end on, so no place moves under the next; what is new follows, as any queue's rest does.
        let stays: std::collections::HashSet<&str> = queue.iter().map(|t| t.entry.as_str()).collect();
        for p in (0..self.queue.len()).rev().filter(|p| *p != at) {
            if stays.contains(self.queue[p].entry.as_str()) {
                continue;
            }
            if p < self.held {
                self.rpc.call("Playlist.Remove", json!({ "playlistid": PLAYLIST, "position": p })).await?;
                self.held -= 1;
            }
            self.queue.remove(p);
        }
        (self.queue, self.now.index, self.queue_changed) = (queue, to as i64, true);
        Ok(())
    }

    /// Repeat's round's turn (`drive`'s, after each read); failed, looked at again with the next.
    async fn round_due(&mut self) {
        if let Err(e) = self.keep_round().await {
            let error = format!("{e:#}");
            tracing::warn!(target: "playon", player = self.name.as_str(), error, "cannot keep its round");
        }
    }

    /// The sleep timer, looked at with each read: its time come, or the track it waited for over.
    async fn keep_sleep(&mut self) {
        let Some(s) = self.sleep else { return };
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let due = s.at_ms.is_some_and(|at| at <= now_ms) || (s.end_of_track && self.sleep_place.is_some_and(|p| p != self.now.index));
        if due && self.now.playing {
            let _ = self.pause(json!(false)).await;
        }
        if due {
            self.sleep = None;
            self.sleep_place = None;
        }
    }

    pub fn report(&mut self) -> Report {
        let n = &self.now;
        let with_queue = std::mem::take(&mut self.queue_changed);
        Report {
            index: if n.ours { n.index } else { -1 },
            entry: if n.ours { usize::try_from(n.index).ok().and_then(|i| self.queue.get(i)).map(|t| t.entry.clone()) } else { None },
            version: self.version,
            repeat: Some(self.repeat),
            sleep: Some(self.sleep.unwrap_or_default()),
            position_ms: n.position_ms,
            duration_ms: n.duration_ms,
            playing: n.ours && n.playing,
            volume: self.unducked.unwrap_or(n.volume),
            ducked: self.unducked.is_some(),
            queue: with_queue.then(|| self.queue.clone()),
            ..Report::default()
        }
    }
}

/// The group's silence when it changes; never without a group. `None`, and `m` emptied, once the group's stream went (no
/// one fed it or heard it): the driver's loop then follows the stream made after it.
async fn changed(m: &mut Option<tokio::sync::watch::Receiver<bool>>) -> Option<bool> {
    let Some(silence) = m else { return std::future::pending().await };
    if silence.changed().await.is_ok() {
        return Some(*silence.borrow());
    }
    *m = None;
    None
}

/// Kodi's driver acts as Cratarr itself: its work is begun with the server, not by a request.
const DRIVING: &cratarr_domain::serve::who::Acting = &cratarr_domain::serve::who::Acting::Cratarr;

/// The driver of a Kodi that just joined, with the queue Cratarr holds for it (what Kodi's playlist was filled with before Cratarr
/// started again), or what it still plays of one that moved. None where Kodi stopped answering.
async fn begun(me: std::sync::Arc<PlayOn>, cfg: &KodiConfig, accounts: std::sync::Arc<cratarr_accounts::serve::accounts::Accounts>) -> Option<Driver> {
    let (queue, repeat) = me.get(&cfg.name, DRIVING).map(|v| (v.queue.unwrap_or_default(), v.repeat)).unwrap_or_default();
    let moved = me.moved_unheard(&cfg.name);
    drop(me);
    let mut d = Driver::new(cfg, queue, accounts);
    d.repeat = repeat;
    match d.take_up(moved).await {
        Ok(()) => Some(d),
        Err(e) => {
            let error = format!("{e:#}");
            tracing::warn!(target: "playon", player = cfg.name.as_str(), error, "stopped answering");
            None
        }
    }
}

/// Drives one Kodi for as long as Cratarr runs (the task is aborted when the settings change).
pub async fn drive(play_on: Weak<PlayOn>, cfg: KodiConfig) {
    let rpc = Rpc::new(&cfg);
    let mut warned = false;
    loop {
        if let Err(e) = rpc.call("JSONRPC.Ping", json!({})).await {
            if !warned {
                let error = format!("{e:#}");
                tracing::warn!(target: "playon", player = cfg.name.as_str(), error, "out of reach");
                warned = true;
            }
            tokio::time::sleep(Duration::from_secs(10)).await;
            continue;
        }
        warned = false;
        let Some(me) = play_on.upgrade() else { return };
        // What Kodi is handed it opens by address, signed by Cratarr's server (decision 0043): none, nothing it could open.
        let Some(accounts) = me.accounts.clone() else {
            tracing::warn!(target: "playon", player = cfg.name.as_str(), "not driven: no server to sign what it plays");
            return;
        };
        let Ok(mut commands) = me.connect_kodi(&cfg.name, cfg.owner.as_deref(), DRIVING) else { return };
        let Some(mut d) = begun(me, &cfg, accounts).await else {
            drop(commands);
            tokio::time::sleep(Duration::from_secs(5)).await;
            continue;
        };
        let mut misses = 0;
        // The next read: a deadline of its own, so the fill's chunks (or anything else) do not put it off.
        let mut read_at = tokio::time::Instant::now();
        let mut silence: Option<tokio::sync::watch::Receiver<bool>> = None;
        loop {
            // Following: the group's silence, kept to (its break silences Kodi as it silences the others).
            let leader = d.following.clone();
            if leader.is_none() {
                silence = None;
            } else if silence.is_none() {
                silence = leader.as_deref().and_then(|l| crate::snapcast::Snapcast::instance()?.muted_of(l));
                if let Some(m) = &silence {
                    let mute = *m.borrow();
                    let _ = d.rpc.call("Application.SetMute", json!({ "mute": mute })).await;
                }
            }
            tokio::select! {
                Some(mute) = changed(&mut silence) => {
                    let _ = d.rpc.call("Application.SetMute", json!({ "mute": mute })).await;
                }
                c = commands.next() => {
                    let Some(text) = c else { break };
                    let Ok(v) = serde_json::from_str::<Value>(&text) else { continue };
                    d.told(v).await;
                    // Read at once: what the command did is reported now.
                    read_at = tokio::time::Instant::now() + Duration::from_millis(300);
                }
                _ = tokio::time::sleep_until(d.fill_at), if d.filling() => d.fill_due().await,
                _ = tokio::time::sleep_until(d.renew_at), if d.renewing() => d.renew_due().await,
                _ = tokio::time::sleep_until(d.unstick_at), if d.following.is_none() => d.unstick_due().await,
                _ = tokio::time::sleep_until(read_at) => {
                    match d.read().await {
                        Ok(now) => {
                            misses = 0;
                            d.now = now;
                            if d.following.is_some() {
                                if d.now.playing {
                                    d.keep_in_line().await;
                                } else if d.opened.is_none_or(|o| o.elapsed() > Duration::from_secs(3)) {
                                    // Stopped (its format changed, a network stall): the group's sound again.
                                    let _ = d.open_group().await;
                                }
                            }
                            d.keep_sleep().await;
                            d.round_due().await;
                            let report = d.report();
                            let Some(me) = play_on.upgrade() else { return };
                            // Off the async threads: a new track's ids are SQLite (0.10.2: the slow answers of 2026-10-30).
                            let _ = me.report_off(d.name.clone(), report, DRIVING).await;
                        }
                        Err(e) => {
                            misses += 1;
                            if misses >= MISSES {
                                let error = format!("{e:#}");
                                tracing::warn!(target: "playon", player = d.name.as_str(), error, "stopped answering");
                                break;
                            }
                        }
                    }
                    read_at = tokio::time::Instant::now() + if d.now.playing || d.following.is_some() { POLL_PLAYING } else { POLL_IDLE };
                }
            }
        }
        // Dropped: offline until it answers again.
        drop(commands);
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

#[cfg(any(test, feature = "test-utils"))]
pub mod testing;

#[cfg(test)]
mod tests {
    use super::*;
    use super::testing::t;

    #[tokio::test]
    async fn a_group_s_silence_is_asked_for_anew_once_its_stream_went() {
        let (stream, heard) = tokio::sync::watch::channel(false);
        let mut silence = Some(heard);
        stream.send_replace(true);
        assert_eq!(changed(&mut silence).await, Some(true));
        drop(stream);
        assert_eq!(changed(&mut silence).await, None);
        assert!(silence.is_none(), "so the driver's loop takes the next stream's");
    }

    /// What a case leaves on `d` and its Kodi, as the table writes it: Kodi's own playlist is the queue, and what plays is what is heard.
    async fn left_by(case: &Value, d: &mut Driver, kodi: &std::sync::Mutex<testing::FakeKodi>) -> Value {
        use crate::app::queue_cases::{command, letters, tracks};
        let queue = tracks(case["queue"].as_str().unwrap());
        let at = queue.iter().position(|t| Some(t.entry.as_str()) == case["playing"].as_str()).unwrap();
        d.run(Command::play(queue, at, 0)).await.unwrap();
        d.now = d.read().await.unwrap();
        let _ = d.report();
        for told in case["told"].as_array().unwrap() {
            d.run(command(told)).await.unwrap();
            d.now = d.read().await.unwrap();
        }
        while d.filling() {
            d.fill_step(usize::MAX).await.unwrap();
        }
        let k = kodi.lock().unwrap();
        let letter = |f: &String| cratarr_accounts::serve::access::unsigned(f).rsplit('/').next().unwrap().to_string();
        assert_eq!(k.playlist.iter().map(letter).collect::<Vec<_>>().join(" "), letters(&d.queue), "{}: Kodi's own playlist", case["name"]);
        let mut left = json!({ "queue": letters(&d.queue), "playing": k.sounds.as_ref().map(letter) });
        if k.sounds.is_some() && k.speed == 0.0 {
            left["paused"] = json!(true);
        }
        if case["after"]["reports"] == json!(true) && d.report().queue.is_some() {
            left["reports"] = json!(true);
        }
        left
    }

    /// Kodi's driver over the table every player is held to (shared/queue-commands.json).
    #[tokio::test]
    async fn kodis_driver_does_as_the_table_says() {
        let accounts = cratarr_accounts::serve::accounts::Accounts::open(None, &|_| None, std::sync::Arc::new(|_: &str| {})).unwrap();
        let accounts = std::sync::Arc::new(accounts);
        let table = crate::app::queue_cases::table();
        // What Kodi does otherwise today, by name: one mended goes here and in the table's `today` together.
        let otherwise_today = [
            "remove: the playing one, the last: the queue ends there",
            "move: one the player has played by now",
        ];
        let today: Vec<&str> = table["cases"].as_array().unwrap().iter().filter(|c| c["today"].get("kodi").is_some()).filter_map(|c| c["name"].as_str()).collect();
        assert_eq!(today, otherwise_today);
        let mut otherwise = Vec::new();
        for case in table["cases"].as_array().unwrap().iter().filter(|c| c.get("told").is_some()) {
            let (url, kodi) = testing::fake().await;
            let cfg = KodiConfig { name: "Bedroom".into(), url, stream_from: "http://192.0.2.5:8081".into(), ..KodiConfig::default() };
            let left = left_by(case, &mut Driver::new(&cfg, Vec::new(), accounts.clone()), &kodi).await;
            let due = case["today"].get("kodi").unwrap_or(&case["after"]);
            if left != *due {
                otherwise.push(format!("{}: {left}, not {due}", case["name"]));
            }
        }
        assert!(otherwise.is_empty(), "{}", otherwise.join("\n"));
    }

    /// Play On with nothing of its own on disk, and the sign-ins it signs a Kodi's addresses by.
    async fn play_on(tag: &str) -> std::sync::Arc<PlayOn> {
        use std::sync::Arc;
        let d = std::env::temp_dir().join(format!("cratarr-kodi-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(d.join(cratarr_playlists::playlists::PLAYLIST_DIR)).unwrap();
        let userdata = Arc::new(cratarr_store::userdata::UserData::open(None).unwrap());
        let catalogue = cratarr_discography::discography_catalogue::open_steps::testing::open_as_top(None);
        let own = cratarr_base::source::none_of_its_own();
        let lib = cratarr_base::app::library::Library::new(None, Some(d.to_string_lossy().into_owned()), Vec::new(), Default::default(), None, userdata, None, catalogue, || Ok(false), own).await.unwrap();
        let journal = Arc::new(cratarr_store::journal::Journal::open(None).unwrap());
        let state = cratarr_playlists::sync_state::SyncState::open(None).unwrap();
        let stores = cratarr_playlists::app::playlists::testing::stores_for_tests(&lib, None).await;
        let sync = Arc::new(cratarr_playlists::app::sync::SyncService::new(lib.clone(), stores, state, journal.clone()));
        let accounts = Arc::new(cratarr_accounts::serve::accounts::Accounts::open(None, &|_| None, Arc::new(|_: &str| {})).unwrap());
        PlayOn::new(lib.clone(), Arc::new(cratarr_playlists::app::playlists::PlaylistService::new(lib, sync, journal, None)), Some(accounts), None)
    }

    /// Waits until `so`, at most 8 s: whether it came.
    async fn comes(so: impl Fn() -> bool) -> bool {
        for _ in 0..160 {
            if so() {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        false
    }

    /// A Kodi out of reach while its music is handed to another player plays on: back, it is stopped as any player is, its queue kept.
    #[tokio::test]
    async fn a_kodi_handed_away_from_while_out_of_reach_stops_once_back() {
        use cratarr_domain::serve::who::Acting::Cratarr;
        let (p, (url, kodi)) = (play_on("away").await, testing::fake().await);
        let cfg = KodiConfig { name: "kodi".into(), url: format!("{url}/jsonrpc"), stream_from: "http://192.0.2.5:8081".into(), ..KodiConfig::default() };
        let _tablet = p.connect("tablet", &Cratarr).unwrap();
        let seen = |p: &PlayOn| p.get("kodi", &Cratarr);
        let driver = tokio::spawn(drive(std::sync::Arc::downgrade(&p), cfg.clone()));
        assert!(comes(|| seen(&p).is_some_and(|v| v.online)).await, "it joined");
        p.command("kodi", Command::play(vec![t("tr-1"), t("tr-2")], 0, 0), &Cratarr).await.unwrap();
        assert!(comes(|| seen(&p).is_some_and(|v| v.playing && v.index == 0)).await, "it plays");
        driver.abort();
        assert!(comes(|| seen(&p).is_some_and(|v| !v.online)).await, "out of reach");
        p.command("kodi", Command::Handover { to: "tablet".into() }, &Cratarr).await.unwrap();
        assert_eq!(kodi.lock().unwrap().speed, 1.0, "nothing reached it");

        let driver = tokio::spawn(drive(std::sync::Arc::downgrade(&p), cfg));
        assert!(comes(|| kodi.lock().unwrap().speed == 0.0).await, "it plays on what went to the tablet");
        assert!(comes(|| seen(&p).is_some_and(|v| v.queue_length == 2 && v.index == 0 && !v.playing)).await, "its queue kept: {:?}", seen(&p));
        assert_eq!(kodi.lock().unwrap().playlist.len(), 2);
        driver.abort();
    }

    /// Back playing something of its own, or nothing, it holds none of the music that moved: what is added next is its whole queue.
    #[tokio::test]
    async fn a_kodi_back_with_its_own_music_holds_nothing_of_what_moved() {
        let accounts = cratarr_accounts::serve::accounts::Accounts::open(None, &|_| None, std::sync::Arc::new(|_: &str| {})).unwrap();
        let accounts = std::sync::Arc::new(accounts);
        for stopped in [false, true] {
            let (url, kodi) = testing::fake().await;
            {
                let mut k = kodi.lock().unwrap();
                (k.playlist, k.speed, k.stopped) = (vec!["smb://music/x.flac".into()], 1.0, stopped);
            }
            let cfg = KodiConfig { name: "kodi".into(), url, stream_from: "http://192.0.2.5:8081".into(), ..KodiConfig::default() };
            let mut d = Driver::new(&cfg, Vec::new(), accounts.clone());
            d.take_up(vec![t("tr-1"), t("tr-2")]).await.unwrap();
            assert_eq!((d.queue.len(), d.held, d.report().index), (0, 0, -1), "stopped: {stopped}");
            assert_eq!(kodi.lock().unwrap().speed, 1.0, "left as it is");
        }
    }

    /// Kodi stuck on Cratarr's own link (`stuck_on_own_link`), known from its address alone: after a restart nothing is
    /// held, and the link a Kodi asked for again every 4 s all night was run out (2026-12-09).
    #[test]
    fn kodi_stuck_on_cratarrs_own_run_out_link_is_known_from_its_address() {
        use cratarr_accounts::serve::access::LINK_SECS;
        let (now, from) = (1_000_000, "http://192.0.2.5:8099");
        let at = |host: &str, expires: i64| format!("{host}/s/{expires}/{}/api/file/cratarr/tr-45267", "0".repeat(64));
        assert!(stuck_on_own_link(&at(from, now - 1), from, now, |_| true), "run out: stuck");
        assert!(stuck_on_own_link(&at(from, now - LINK_SECS), from, now, |_| true), "a day gone: stuck");
        assert!(!stuck_on_own_link(&at(from, now + 60), from, now, |_| true), "a minute left: it plays");
        assert!(stuck_on_own_link(&at(from, now + LINK_SECS), from, now, |_| false), "signed with a secret not kept: stuck");
        assert!(
            stuck_on_own_link(&format!("{from}/api/file/cratarr/tr-1?exp={}&sig=a", now + LINK_SECS), from, now, |_| false),
            "a link of the old form, refused: stuck"
        );
        assert!(stuck_on_own_link(&at(&format!("{from}/"), now - 1), &format!("{from}/"), now, |_| true), "the server's address with a slash");
        assert!(!stuck_on_own_link(&at("http://192.0.2.9:8099", now - 1), from, now, |_| true), "another server's file: not ours to stop");
        assert!(!stuck_on_own_link(&format!("{from}/api/albums/cratarr/al-1"), from, now, |_| false), "not a file of Cratarr's");
        assert!(!stuck_on_own_link("smb://films/x.mkv", from, now, |_| false), "Kodi's own file");
        assert!(!stuck_on_own_link("", from, now, |_| false), "nothing playing");
    }

    /// Which addresses a step signs anew (`to_renew`).
    #[test]
    fn which_addresses_are_signed_anew() {
        use cratarr_accounts::serve::access::LINK_SECS;
        let now = 1_000_000;
        let queue: Vec<String> = (1..=5).map(|i| format!("http://h/api/file/cratarr/tr-{i}")).collect();
        let at = |i: usize, expires: i64| format!("http://h/s/{expires}/{}/api/file/cratarr/tr-{i}", "0".repeat(64));
        let (aging, fresh) = (now + LINK_SECS / 2 - 1, now + LINK_SECS - 60);
        // 1 and 2 aging, 3 unsigned, 4 fresh, Kodi's own at 5.
        let files = vec![at(1, aging), at(2, aging), queue[2].clone(), at(4, fresh), "smb://films/x.mkv".to_string()];
        assert_eq!(to_renew(&files, &queue, Some(1), now, |_| true), [2, 0], "after the playing one first; never it, a fresh one or Kodi's own");
        assert_eq!(to_renew(&files, &queue, None, now, |_| true), [0, 1, 2]);
        assert_eq!(to_renew(&files, &queue, Some(4), now, |_| true), [0, 1, 2]);
        assert_eq!(to_renew(&files[..2], &queue, Some(0), now, |_| true), [1], "no further than Kodi holds");
        assert_eq!(to_renew(&files, &queue[..1], None, now, |_| true), [0], "no further than the queue");
        assert_eq!(to_renew(&[at(1, now + LINK_SECS / 2)], &queue[..1], None, now, |_| true), Vec::<usize>::new(), "half a day left: kept");
        assert_eq!(to_renew(&[format!("{}?exp={}&sig=a", queue[0], now + LINK_SECS)], &queue[..1], None, now, |_| true), [0], "a link of the old form");
        assert_eq!(to_renew(&[at(2, fresh - LINK_SECS)], &queue[..1], None, now, |_| true), Vec::<usize>::new(), "another track at its place");
        assert_eq!(to_renew(&[at(1, now - 1)], &queue[..1], Some(0), now, |_| true), Vec::<usize>::new(), "the playing one, even run out");
    }

    /// The audit of 0.18.8 (the owner: 0.19's changes): a link the server no longer admits (signed with a secret not kept) is
    /// signed anew however long it has left, as one running out is; one that holds is kept. The secret's own fix keeps it from
    /// changing; this is the net behind it.
    #[test]
    fn a_link_the_server_no_longer_admits_is_signed_anew() {
        use cratarr_accounts::serve::access::link_holds;
        use cratarr_accounts::serve::access::LINK_SECS;
        use cratarr_accounts::serve::access::sign_with;
        let now = 1_000_000;
        let queue: Vec<String> = (1..=2).map(|i| format!("http://h/api/file/cratarr/tr-{i}")).collect();
        let (kept, lost) = (b"the kept secret".as_slice(), b"a secret gone".as_slice());
        let files = vec![sign_with(kept, &queue[0], now + LINK_SECS), sign_with(lost, &queue[1], now + LINK_SECS)];
        assert!(link_holds(kept, &files[0], now) && !link_holds(kept, &files[1], now));
        assert_eq!(to_renew(&files, &queue, None, now, |f| link_holds(kept, f, now)), [1], "the fresh link of a lost secret only");
    }

    #[test]
    fn addresses_and_times() {
        assert_eq!(address("http://h:8081/", &t("tr 1")), "http://h:8081/api/file/cratarr/tr%201");
        // A Bandcamp preview from Cratarr too, never from Bandcamp (decision 0071, amended).
        let preview = QueueTrack { source: "bandcamp".into(), id: cratarr_outside::bandcamp::track_id("https://a.bandcamp.com/album/b", 1), ..QueueTrack::default() };
        assert_eq!(address("http://h:8081", &preview), format!("http://h:8081/api/file/bandcamp/{}", preview.id));
        assert_eq!(ms_of(&kodi_time(3_723_456)), 3_723_456);
    }
}
