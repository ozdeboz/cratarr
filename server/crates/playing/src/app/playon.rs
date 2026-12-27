//! Play On (decision 0031): the players Cratarr commands, and what each plays.
//!
//! A player is the Android app (android/). It keeps `GET /api/players/{name}/connect` open (server-sent events: the
//! commands for it) and reports what it plays with `PUT /api/players/{name}/state`. Home Assistant, or anything else,
//! reads `GET /api/players`, commands a player with `POST /api/players/{name}/command`, and is told of every change:
//! the player list is POSTed to each webhook (`GET`/`PUT /api/players/settings`, kept in `players.json`).
//!
//! Players live in memory: one whose connection is closed is offline; one not heard of since the start is unknown.

use cratarr_domain::ids::AccountId;
use std::collections::HashMap;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, mpsc};

use cratarr_rules::{How, QUEUE_MOST};
use cratarr_base::{app::queue_base::PlayedOn, app::queue_base::Repeat, app::queue_base::Then};
use super::queue::Queue;
use super::{radio::Autoplay, radio::from_old};
use cratarr_domain::{app::radio_base::AutoplayMode, app::radio_base::Within};
use cratarr_rules::{radio::Mode as RadioMode, radio::RadioBy};
use cratarr_playlists::app::playlists::PlaylistService;
use cratarr_core::app::error::ToggleError;

mod along;
use cratarr_base::{app::along_base::FollowTarget, app::playon_base::AnnounceState, app::playon_base::Announcing, app::playon_base::AutoplayView, app::playon_base::Command, app::playon_base::Landing, app::playon_base::LinkView, app::playon_base::MovedTo, app::playon_base::Notice, app::playon_base::Output, app::playon_base::PlayerView, app::playon_base::PlayFrom, app::playon_base::QueueItem, app::playon_base::QueueTrack, app::playon_base::ReportedLink, app::playon_base::Sleep, app::playon_base::TrackIds};
use cratarr_base::app::playon_base::{STRAYED, present};
use cratarr_catalogue::catalogue_ext::CatalogueLinks;
use cratarr_index::index_data::IndexData;
use crate::app::playing_catalogue::PlayingCatalogue;

/// A player not heard from (a report, the 30 s heartbeat) for this long is offline, even if its connection still looks
/// open: a device that lost power or the network leaves the connection open until a write fails, minutes later.
const LEASE: Duration = Duration::from_secs(75);
/// The players' leases looked at as a schedule on the runner (SCENARIOS-RN2 RN2.1), every 15 s.
pub const WATCH_KIND: &str = "players";
pub const WATCH_EVERY: Duration = Duration::from_secs(15);
/// A player not heard from for this long (longer than its 30 s heartbeat) gives way to another page of the same
/// account taking up its name.
pub const QUIET: Duration = Duration::from_secs(35);
/// A wind is counted on from its report at its speed this long at most (0.11.1: a driven player's wind shown as it is,
/// 2026-10-30): a winding player reports every quarter to third of a second (a page every 250 ms, the app every 300);
/// one silent longer has stopped or is late, and at tens of times its music's speed a guess carries it far.
const WIND_COUNTED: Duration = Duration::from_secs(2);
/// Changes reaching the webhooks within this long go out as one.
const SETTLE: Duration = Duration::from_millis(300);
/// A player back without its queue plays on only if it was heard this recently (an app updated, or crashed and started
/// again); gone longer, its queue comes back paused (the owner, 2026-11-04).
const PLAY_ON_WITHIN: Duration = Duration::from_secs(5 * 60);
/// How long a webhook may take to answer.
const WEBHOOK_TIMEOUT: Duration = Duration::from_secs(5);

/// What a player reports.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, rename = "PlayerReport"))]
pub struct Report {
    /// The playing track's place in the queue; -1 with nothing loaded.
    pub index: i64,
    /// The entry that plays (decision 0033); apps from before it say only `index`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub entry: Option<String>,
    /// The queue's version in the last command the player took: a queue it reports from before Cratarr's latest edit
    /// reached it is not taken (that edit is on its way). Apps from before it leave it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub version: Option<u64>,
    /// Its repeat mode, as it applies it (it may change it itself: a new play turns repeat one off).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub repeat: Option<Repeat>,
    /// Its sleep timer, as it keeps it; none set (or one that fired) is left out or null.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional = nullable))]
    pub sleep: Option<Sleep>,
    /// Its Radio (decision 0036, amended): on or off. Apps from before the amendment report their Autoplay here, as an
    /// object; apps from before 0036 leave it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub radio: Option<ReportedRadio>,
    /// What its Radio's inserts are like, and how many follow each own track; left out: not said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub radio_by: Option<RadioBy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub radio_count: Option<u8>,
    /// Whether its Radio and Autoplay leave favourites out; left out: not said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub skip_favourites: Option<bool>,
    /// Its Autoplay: the setting, or null while off; left out: not said.
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub autoplay: Option<Option<Autoplay>>,
    pub position_ms: u64,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    pub playing: bool,
    /// 0 to 100.
    #[serde(default = "full_volume")]
    pub volume: u8,
    #[serde(default)]
    pub ducked: bool,
    /// An announcement it plays or last played (Command::Announce): Home Assistant waits on it. Apps from before it
    /// leave it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub announce: Option<Announcing>,
    /// The whole queue when it changed since the last report; `None` keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub queue: Option<Vec<QueueTrack>>,
    /// Its own view of its link to Cratarr (decision 0045); apps from before it leave it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub link: Option<ReportedLink>,
    /// Why it does not play what it was told to: the device would not let it (decision 0031, amended 2026-10-19). Left
    /// out or null: nothing holds it back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub held: Option<String>,
    /// Tape rewind under way (0.9.10): `position_ms` goes back to the start as the clip plays, so it is not counted on
    /// from the report. Apps from before leave it out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rewinding: bool,
    /// Asked to play from rest and not sounding yet (0.9.14, the owner: the waveform shows the truth, grey until it
    /// sounds). The tape's own stops and starts are not this. Apps from before leave it out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub starting: bool,
    /// How it moves (0075): track ms per ms, signed, and how fast that changes a second; a page following it counts on
    /// from them, as the app's own page does (the audit, 2026-10-29: the app sent them and they were dropped here).
    /// Players from before leave them out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub speed_x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub accel_x: Option<f64>,
    /// Where its hold lands (0.11.1: a driven player's wind shown as it is, 2026-10-30), as a page says it while it holds;
    /// null once it holds no more. Left out: not said (apps and pages from before, a page in a group).
    #[serde(default, deserialize_with = "landing_said", skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub landing: Option<Option<Landing>>,
    /// Radio or Autoplay found nothing for its playing track (RD1.4), while that stands; left out otherwise. One not read as a
    /// notice is none, and the report is still taken.
    #[serde(default, deserialize_with = "notice_said", skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub notice: Option<Notice>,
    /// The direction knob as set (0.9.12): `L` backwards, `R` (or left out) forwards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub direction: Option<String>,
    /// Level the volume as the player has it (0.9.12): on, how a track not measured is taken, and what it turns the
    /// playing track down by now (dB, 0 or less). Players from before leave them out: off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub levelling: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub level_unknown: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub level_db: Option<f64>,
    /// `device` while the app plays the device's own music (decision 0052, local mode): the rest of this report is that
    /// player's, and Cratarr's queue is left as it was. Left out: Cratarr's music, as ever.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub mode: Option<String>,
    /// In local mode, the track that plays (the device's own: Cratarr cannot serve it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub device_track: Option<DeviceTrack>,
    /// Where its sound goes now (decision 0033, amended 2026-10-19), as its app tells: left out by pages, Kodi and
    /// apps from before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub output: Option<Output>,
    /// Which queue it plays, and its name (decision 0033, amended): another id than Cratarr's is a queue the player
    /// started itself, and the one before is kept. Apps from before leave them out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub queue_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub queue_name: Option<String>,
}

/// A report's `landing` (0.11.1): left out, not said (`None`, its default); null, or one not read as a landing, none
/// (`Some(None)`): a report is never refused for it.
fn landing_said<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<Landing>>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(Some(serde_json::from_value(v).ok()))
}

fn notice_said<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Notice>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(v).ok())
}

/// A track of a device's own music, as its app tells it in local mode (decision 0052).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DeviceTrack {
    pub name: String,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default)]
    pub album: Option<String>,
}

/// A report's mode for the device's own music (decision 0052).
const DEVICE_MODE: &str = "device";

/// Why Cratarr refuses to change a device's queue in local mode (decision 0052).
pub const OWN_MUSIC: &str = "That device plays its own music.";

fn full_volume() -> u8 {
    100
}

/// A report's `radio`: Radio's switch, or (an app from before the amendment) its Autoplay as the radio was then.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(untagged)]
pub enum ReportedRadio {
    On(bool),
    Old(RadioState),
}

/// A player's radio as apps before the amendment report it: on with its mode and seed, or off. Taken as Autoplay.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RadioState {
    pub on: bool,
    #[serde(default)]
    pub mode: RadioMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seed: Vec<String>,
    /// What it plays inside, when it does ("Play as radio"; decision 0094: the page's collection).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub within: Option<Within>,
}

/// How many of the tracks a queue let go of are remembered. Past them the oldest is forgotten: a player that plays such a one on is
/// shown at no track, and its queue is not sent, as it may be the player's own new queue, not told here yet.
const GONE_KEPT: usize = 50;

/// How many tracks `play {library}` picks when not told.
const LIBRARY_PICK: usize = 100;

/// How long a player shows where its music went, unless it plays again first.
pub const MOVED_SHOWN: Duration = Duration::from_secs(5 * 60);

/// How many moves on Play On follows from a player to where its music is now (`PlayOn::moved_on`).
const MOVES_FOLLOWED: usize = 4;

/// A view as compared for news (a change pushed to the pages and the webhooks): its place moves on as counted and is no
/// news. Its speed is, in along's twentieths (0.11.1: a wind's speed changes as it goes; a group's drift in the third
/// decimal is no news), and how fast that changes is not.
fn still(v: &PlayerView) -> PlayerView {
    PlayerView { position_ms: 0, position_at: 0, seen: 0, speed_x: v.speed_x.map(|s| along::rate(Some(s)) as f64), accel_x: None, ..v.clone() }
}

/// Saved in `players.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(export))]
pub struct PlayOnSettings {
    /// Addresses the player list is POSTed to on every change (`{"players": [...]}`).
    #[serde(default)]
    pub webhooks: Vec<String>,
    /// Each player's speaker delay (decision 0037): how late its speaker sounds, in ms; in a group it plays that much
    /// earlier. Set with `PUT /api/players/{name}/delay`; kept when the webhooks are saved.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub delays: std::collections::BTreeMap<String, u16>,
    /// The players that have ever been in a group (the owner, 2026-10-24: only they need a speaker delay, so only they
    /// are listed for one); kept when the webhooks are saved, a player forgotten leaves it.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub grouped: std::collections::BTreeSet<String>,
    /// Kodis Cratarr plays on (their passwords are never shown: blank keeps the saved one).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kodi: Vec<super::kodi::KodiConfig>,
}

/// The Play On settings as the page sees them: no password, whether one is set, and Cratarr's address on the local
/// network as a Kodi's default `stream_from`.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(export))]
pub struct PlayOnSettingsView {
    pub webhooks: Vec<String>,
    pub kodi: Vec<KodiView>,
    pub stream_default: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(export))]
pub struct KodiView {
    pub name: String,
    pub url: String,
    pub user: String,
    pub password_set: bool,
    pub stream_from: String,
}

/// The most a speaker delay can be (ms): well inside the group's buffer, which snapclient shortens by it.
pub const MAX_DELAY_MS: u16 = 500;

pub struct Entry {
    /// The open connection, as (its number, where its commands go).
    pub connection: Option<(u64, mpsc::Sender<String>)>,
    /// The id the player gave its connection (`X-Cratarr-Connection`; a page's own id), for the log (decision 0045).
    conn: Option<String>,
    /// Offline since, and how its last connection ended, and when (decision 0045).
    pub offline_since: Option<SystemTime>,
    ended: Option<(&'static str, SystemTime)>,
    seen: SystemTime,
    /// When its last report came (a connection is not one): whether it plays on when it comes back ([`PLAY_ON_WITHIN`]).
    pub reported: SystemTime,
    /// When it was last heard from, for the lease.
    pub heard: Instant,
    /// Cratarr's ids of the track that plays, looked up when it changes, with that track (`source`, `id`): shown only
    /// while it is still the one that plays, as a queue changed here first moves on before the player reports.
    ids: (Option<(String, String)>, TrackIds),
    /// Album ids from the tracks' own sources, for tracks queued without one (`source\nid` → album id).
    album_ids: HashMap<String, String>,
    pub report: Report,
    /// Its queue, held here (decision 0033).
    queue: Queue,
    /// When `report` came.
    at: Instant,
    /// Connected and not yet heard from: its first report says whether it came back without its queue.
    fresh: bool,
    /// The queue's version in the last edit told to the player: what a report must have seen to be taken.
    told: u64,
    /// Tracks its queue let go of by an edit, the latest last (at most `GONE_KEPT`): what a player that plays one on is known by.
    gone: Vec<QueueTrack>,
    /// The queue's version sent again to a player that played on a track let go of: once a version.
    sent_again: Option<u64>,
    /// Its queue was given back on this connection, and it has not reported since with the version that came with it.
    giving_back: bool,
    /// The tracks of a queue handed over from it while it was offline (the handover's stop could not reach it): back
    /// and still playing one of them, it is stopped then.
    moved: Vec<QueueTrack>,
    /// The leader of the group it plays in (itself when it leads), decision 0037.
    leader: Option<String>,
    /// When it joined its group, counted: the longest-joined leads when the leader leaves.
    joined: u64,
    pub kind: PlayerKind,
    /// A page's own id (one per browser tab), while a page is this player: another page may not take its name.
    pub page: Option<String>,
    /// The account it is a device of (decision 0051): only they play on it. None: from before accounts, the owner's.
    pub owner: Option<String>,
    /// Shared with everyone on this Cratarr (0.9.8, the owner): others see it and Play On to it as its owner does; its
    /// settings, log and removal stay its owner's (and administrators').
    pub shared: bool,
    /// What it shows the sync server it is (decision 0051), told it with its group; new with each start of Cratarr.
    secret: String,
    /// Its queues left behind, newest first (decision 0033, amended: queue history); a browser's too (0.12, the owner:
    /// a desktop app driven from the tablet showed none to switch back to).
    kept: Vec<Kept>,
    /// While it plays the device's own music (decision 0052, local mode): its last report then, and when it came.
    device: Option<(Report, Instant)>,
    /// Goes up whenever that list changes, so a page asks for it again.
    kept_version: u64,
    /// The player it follows (decision 0079), and whether its own listener paused it meanwhile (its pause and resume
    /// stay its own, the owner 2026-10-30).
    following: Option<FollowTarget>,
    pub held: bool,
    /// When it was last put in line (a play or a seek sent): its reports just after are not judged.
    pub lined: Option<Instant>,
    /// When it followed (epoch seconds: from, and until once it stopped), the latest last: a play it tells later is
    /// known as heard while following.
    follow_spans: Vec<(i64, Option<i64>)>,
    /// It was set following from away from home: where the music it follows moves, the shared-device fence is
    /// judged as then.
    follow_away: bool,
    /// Where a handover moved its music, and since when (`PlayerView::moved_to`).
    pub moved_to: Option<(MovedTo, Instant)>,
}

/// What a player is: the app; a Kodi (driven by Cratarr, app::kodi); a page in a browser, a player while it is open
/// (decision 0033; 0031 amended). In a group a Kodi and a page follow, never lead (decision 0037).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PlayerKind {
    #[default]
    App,
    Kodi,
    Browser,
}

impl PlayerKind {
    fn name(self) -> &'static str {
        match self {
            PlayerKind::App => "app",
            PlayerKind::Kodi => "kodi",
            PlayerKind::Browser => "browser",
        }
    }

    /// Whether it sync plays, so a measure asks it what it plays (decision 0037): the app alone. A page never plays in a group
    /// (decision 0033), and a Kodi's driver answers no sample (app::kodi), so asking either only waits out the measure.
    fn syncs(self) -> bool {
        self == PlayerKind::App
    }
}

impl Entry {
    pub fn new() -> Self {
        Self {
            connection: None,
            conn: None,
            offline_since: None,
            ended: None,
            seen: SystemTime::now(),
            reported: UNIX_EPOCH,
            heard: Instant::now(),
            ids: (None, TrackIds::default()),
            album_ids: HashMap::new(),
            report: Report { index: -1, volume: 100, ..Report::default() },
            queue: Queue::default(),
            at: Instant::now(),
            fresh: false,
            told: 0,
            gone: Vec::new(),
            sent_again: None,
            giving_back: false,
            moved: Vec::new(),
            leader: None,
            joined: 0,
            kind: PlayerKind::App,
            page: None,
            owner: None,
            shared: false,
            secret: new_secret(),
            kept: Vec::new(),
            kept_version: 0,
            device: None,
            following: None,
            held: false,
            lined: None,
            follow_spans: Vec::new(),
            follow_away: false,
            moved_to: None,
        }
    }

    /// Where its music went, while that is shown.
    fn moved_now(&self) -> Option<&MovedTo> {
        self.moved_to.as_ref().filter(|(_, since)| since.elapsed() < MOVED_SHOWN).map(|(m, _)| m)
    }

    /// The queue that plays, as it stands now, to be kept as it is left behind; none when there is none. A browser's
    /// too, as its reports gave it (0.12, amending decision 0033: its own list in the page stays, for when it is
    /// offline).
    fn standing(&self) -> Option<Kept> {
        if self.queue.tracks.is_empty() {
            return None;
        }
        let index = usize::try_from(self.index()).ok();
        let entry = index.and_then(|i| self.queue.tracks.get(i)).map(|t| t.entry.clone()).filter(|e| !e.is_empty());
        Some(Kept { queue: self.queue.clone(), entry, position_ms: self.position_now(), playing: self.report.playing, updated: now_secs() })
    }

    /// A queue left behind, kept: first, in place of an earlier copy of it; a queue from before gets an id and a name.
    /// At most `QUEUES` in all with the one that plays: the oldest not renamed goes first, a renamed one stays.
    fn keep(&mut self, k: Option<Kept>) {
        let Some(mut k) = k else { return };
        if k.queue.id.is_empty() {
            k.queue.id = super::queue::new_entry();
        }
        if k.queue.name.is_empty() {
            k.queue.name = name_of(&k.queue.tracks);
        }
        self.kept.retain(|x| x.queue.id != k.queue.id);
        self.kept.insert(0, k);
        while self.kept.len() >= QUEUES {
            let Some(oldest) = self.kept.iter().rposition(|x| !x.queue.renamed) else { break };
            self.kept.remove(oldest);
        }
        self.kept_version += 1;
    }

    /// The list a page shows: the queue that plays (marked) and those left behind, newest first.
    fn queues(&self) -> Vec<QueueItem> {
        let playing = (!self.queue.tracks.is_empty()).then(|| QueueItem {
            id: self.queue.id.clone(),
            name: if self.queue.name.is_empty() { name_of(&self.queue.tracks) } else { self.queue.name.clone() },
            tracks: self.queue.tracks.len(),
            from: self.queue.from.clone(),
            updated: self.queue.started,
            playing: true,
            played_on: self.queue.played_on.clone(),
        });
        let kept = self.kept.iter().map(|k| QueueItem {
            id: k.queue.id.clone(),
            name: k.queue.name.clone(),
            tracks: k.queue.tracks.len(),
            from: k.queue.from.clone(),
            updated: k.updated,
            playing: false,
            played_on: k.queue.played_on.clone(),
        });
        playing.into_iter().chain(kept).collect()
    }

    /// Whether its last report was made with the latest edit told to it: what it says then is so, no edit is on its way.
    fn caught_up(&self) -> bool {
        self.report.version.is_some_and(|v| v >= self.told)
    }

    /// The place of the entry that plays: found by its entry where the player says it. An entry the queue does not hold is at no
    /// place (-1) once the player has the latest edit: never what stands at its number. While an edit is on its way, and for an app
    /// that says no entry, as the player counts.
    fn index(&self) -> i64 {
        match self.report.entry.as_deref() {
            Some(e) => self.queue.at(e).map_or_else(|| if self.caught_up() { -1 } else { self.report.index }, |i| i as i64),
            None => self.report.index,
        }
    }

    /// The track let go of that it plays on, by its own word (`index` at no place); none where it plays one of its queue.
    fn strays_on(&self) -> Option<&QueueTrack> {
        let entry = self.report.entry.as_deref().filter(|e| self.caught_up() && self.queue.at(e).is_none())?;
        self.gone.iter().rev().find(|t| t.entry == entry)
    }

    /// The track it plays: its queue's, or the one let go of that it plays on.
    fn playing_track(&self) -> Option<&QueueTrack> {
        usize::try_from(self.index()).ok().and_then(|i| self.queue.tracks.get(i)).or_else(|| self.strays_on())
    }

    /// The place its queue has played up to, for an edit: where it is, or before the one that follows a track let go of.
    fn reached(&self) -> Option<usize> {
        let index = if self.strays_on().is_some() { self.report.index - 1 } else { self.index() };
        usize::try_from(index).ok()
    }

    /// The tracks an edit took out of its queue (`after`), remembered.
    fn let_go(&mut self, after: &Queue) {
        self.gone.extend(self.queue.tracks.iter().filter(|t| !t.entry.is_empty() && after.at(&t.entry).is_none()).cloned());
        let over = self.gone.len().saturating_sub(GONE_KEPT);
        self.gone.drain(..over);
    }

    /// Its queue as a play of it, for a player that lost it or does not follow it: from the track at `index`, at a version of its own.
    /// What the player was told before (its group, as it connected, carries the queue's version too) must not count as having this
    /// queue (the tablet's queue was taken as empty at 00:36, 2026-10-18, by a report with its group's version).
    fn whole_again(&mut self, index: usize, position_ms: u64, paused: bool) -> Command {
        self.queue.version += 1;
        let (queue_id, queue_name) = ((!self.queue.id.is_empty()).then(|| self.queue.id.clone()), (!self.queue.name.is_empty()).then(|| self.queue.name.clone()));
        Command::Play { from: PlayFrom::default(), tracks: Some(self.queue.tracks.clone()), index, position_ms, shuffle: false, paused, queue_id, queue_name }
    }

    /// What brings a player that plays on a track let go of back to its queue, once a version: the queue again from the track that came
    /// next, paused at the last where none did; a stop where nothing is left.
    fn brought_back(&mut self) -> Option<Command> {
        self.strays_on()?;
        if self.sent_again == Some(self.queue.version) {
            return None;
        }
        let (at, len) = (usize::try_from(self.report.index).unwrap_or(0), self.queue.tracks.len());
        let command = if len == 0 {
            self.queue.version += 1;
            Command::Stop { moved_to: None, kept: false }
        } else {
            self.whole_again(at.min(len - 1), 0, !self.report.playing || at >= len)
        };
        self.sent_again = Some(self.queue.version);
        Some(command)
    }

    fn online(&self) -> bool {
        self.connection.is_some() && self.heard.elapsed() < LEASE
    }

    /// Where it is in its track now: as it last reported, moved on by the time since while it plays and is there. A
    /// player gone away stays where it last said (2026-10-24: one left playing read 14.6 hours into a song, and a
    /// browser taken up again was told to start 36 minutes into a track of 2:23).
    fn position_now(&self) -> u64 {
        let on = self.online();
        if let Some((d, at)) = &self.device {
            let mut p = d.position_ms;
            if d.playing && on {
                p += at.elapsed().as_millis() as u64;
                if let Some(len) = d.duration_ms {
                    p = p.min(len);
                }
            }
            return p;
        }
        let r = &self.report;
        // A wind (0.11.1: a driven player's wind shown as it is, 2026-10-30): on at the speed it says, back or forth, so a
        // view made between its reports (another player's change, a page asking) shows where it is, not where it was.
        if let Some(v) = self.winding_at().filter(|_| on) {
            let ms = self.at.elapsed().min(WIND_COUNTED).as_millis() as f64;
            let p = (r.position_ms as f64 + v * ms).max(0.0) as u64;
            return r.duration_ms.map_or(p, |d| p.min(d));
        }
        let mut position_ms = r.position_ms;
        if r.playing && on && !r.rewinding {
            position_ms += self.at.elapsed().as_millis() as u64;
            if let Some(d) = r.duration_ms {
                position_ms = position_ms.min(d);
            }
        }
        position_ms
    }

    /// The speed it winds at, as it says (0.11.1): one other than its music's own (1) and other than still (0), in
    /// along's twentieths (a group's drift in the third decimal is its music's own), while it plays or winds. None
    /// otherwise, and for a player that says no speed: counted on as before.
    fn winding_at(&self) -> Option<f64> {
        let r = &self.report;
        let v = r.speed_x.filter(|v| v.is_finite())?;
        ((r.playing || r.rewinding) && !matches!(along::rate(Some(v)), 0 | 20)).then_some(v)
    }

    fn view(&self, name: &str, with_queue: bool) -> PlayerView {
        let mut v = self.cratarr_view(name, with_queue);
        // Local mode (decision 0052): the device's own music is what plays.
        if let Some((d, at)) = &self.device {
            let t = d.device_track.clone().unwrap_or_default();
            let mut position_ms = d.position_ms;
            if d.playing && self.online() {
                position_ms += at.elapsed().as_millis() as u64;
                if let Some(len) = d.duration_ms {
                    position_ms = position_ms.min(len);
                }
            }
            v.mode = DEVICE_MODE;
            v.state = if d.playing { "playing" } else { "paused" };
            (v.playing, v.position_ms, v.duration_ms, v.index, v.queue_length) = (d.playing, position_ms, d.duration_ms, -1, 0);
            // How that music moves, as its report says (none: the deck's speed is Cratarr's music's).
            (v.speed_x, v.accel_x, v.landing) = (d.speed_x, d.accel_x, d.landing.clone());
            (v.title, v.artist, v.album) = (Some(t.name).filter(|n| !n.is_empty()), t.artist, t.album);
            (v.track, v.ids, v.current_entry_id) = (None, TrackIds::default(), None);
            v.queue = with_queue.then(Vec::new);
        }
        v
    }

    /// The view of Cratarr's music on it.
    fn cratarr_view(&self, name: &str, with_queue: bool) -> PlayerView {
        let r = &self.report;
        let position_ms = self.position_now();
        let index = self.index();
        let track = self.playing_track().cloned().map(|mut t| {
            if t.album_id.is_none() {
                t.album_id = self.album_ids.get(&format!("{}\n{}", t.source, t.id)).cloned();
            }
            t
        });
        let secs = |t: SystemTime| t.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        PlayerView {
            name: name.to_string(),
            online: self.online(),
            link: LinkView {
                offline_since: self.offline_since.filter(|_| !self.online()).map(secs),
                ended: self.ended.map(|(why, _)| why),
                ended_at: self.ended.map(|(_, at)| secs(at)),
                own: self.report.link.clone(),
            },
            state: if track.is_none() {
                "stopped"
            } else if r.playing {
                "playing"
            } else {
                "paused"
            },
            seen: self.seen.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
            playing: r.playing,
            index,
            position_ms,
            position_at: SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
            duration_ms: r.duration_ms,
            volume: r.volume,
            ducked: r.ducked,
            announce: r.announce.clone(),
            held: r.held.clone(),
            rewinding: r.rewinding,
            starting: r.starting,
            // As it says them, for a page driving it to count on from (0.11.1: a driven player's wind shown as it is).
            speed_x: r.speed_x,
            accel_x: r.accel_x,
            landing: r.landing.clone(),
            // As it says it (RD1.4): a page steering it shows it once; none when its report leaves it out.
            notice: r.notice.clone(),
            direction: if r.direction.as_deref() == Some("L") { "L" } else { "R" },
            levelling: r.levelling.unwrap_or(false),
            level_unknown: r.level_unknown.clone(),
            level_db: r.level_db,
            output: r.output.clone(),
            queue_length: self.queue.tracks.len(),
            repeat: self.queue.repeat,
            shuffled: false,
            sleep: r.sleep.filter(|s| s.at_ms.is_some() || s.end_of_track),
            radio: self.queue.radio,
            radio_by: self.queue.radio_by,
            radio_count: self.queue.radio_count(),
            skip_favourites: self.queue.skip_favourites,
            autoplay: self.queue.autoplay.as_ref().map(|a| AutoplayView { mode: a.mode, albums: a.albums, restart: a.restart }),
            queue_version: self.queue.version,
            queue_started: self.queue.started,
            title: track.as_ref().map(|t| t.name.clone()),
            artist: track.as_ref().and_then(|t| t.artist.clone()),
            album: track.as_ref().and_then(|t| t.album.clone()),
            ids: if self.ids.0 == key(track.as_ref()) { self.ids.1.clone() } else { TrackIds::default() },
            current_entry_id: track.as_ref().map(|t| t.entry.clone()).filter(|e| !e.is_empty()),
            group: self.leader.clone(),
            delay_ms: 0,
            grouped: false,
            // Whose it is: set for the asking account (`whose_view`).
            shared: false,
            mine: true,
            owner: None,
            kind: self.kind.name(),
            track,
            queue: with_queue.then(|| self.queue.tracks.clone()),
            queues: Some(self.queues()),
            queues_version: self.kept_version,
            mode: "cratarr",
            following: self.following.clone(),
            // Others' and the requests: filled where all players are known (`view_in`, `list_for`).
            followers: Vec::new(),
            queue_requests: 0,
            moved_to: self.moved_now().cloned(),
        }
    }
}

impl PlayOn {
    /// Whose players the running request reaches (decision 0051): its account's own. `None`: every one, for Cratarr's own
    /// work (a task of its own, a signed link), and for the owner while signing in is off (one user, whose they all are).
    pub fn whose(&self, acting: &cratarr_domain::serve::who::Acting) -> Option<AccountId> {
        let accounts = self.accounts.as_ref()?;
        let acting_now = acting;
        let user = acting_now.account()?.to_string();
        if !accounts.sign_in_required() && accounts.users.owner().as_deref() == Some(user.as_str()) {
            return None;
        }
        Some(AccountId::from_raw(user))
    }

    /// The first administrator: a player from before accounts is theirs.
    fn first_owner(&self) -> Option<String> {
        self.accounts.as_ref().and_then(|a| a.users.owner())
    }
}

impl PlayOn {
    /// The account player `name` is of (one from before accounts: the first administrator's).
    fn account_of(&self, name: &str) -> Option<String> {
        self.entries().get(name).and_then(|e| e.owner.clone()).or_else(|| self.first_owner())
    }
}

/// Whether an account's settings arm Autoplay for a new queue, and with which mode and albums (0.9.5): `autoplay`'s
/// `arm` (absent: armed), its `mode` and `albums` as defaults; an old `autoplay: null` was Autoplay off: not armed.
fn armed(settings: &serde_json::Value) -> Option<(cratarr_domain::app::radio_base::AutoMode, bool)> {
    let a = match settings.get("autoplay") {
        Some(serde_json::Value::Null) => return None,
        Some(a) => a.clone(),
        None => serde_json::json!({}),
    };
    if a["arm"].as_bool() == Some(false) {
        return None;
    }
    let mode = serde_json::from_value(a["mode"].clone()).unwrap_or_default();
    Some((mode, a["albums"].as_bool().unwrap_or(false)))
}

/// The id a name means among playlists, each (id, name, the asker's own) (X6): an id as it is; else the one of that very name, the
/// asker's own first, another's where it is the one alone of that name (Y12: two others' of one name are alike); else the one alone
/// of it regardless of capitals. None where none is, or several are alike: then no playlist is meant. Pure.
fn named_in(list: &[(String, String, bool)], asked: &str) -> Option<String> {
    if list.iter().any(|(id, ..)| id == asked) {
        return Some(asked.to_string());
    }
    let exact = |mine: bool| list.iter().filter(move |(_, name, own)| name == asked && *own == mine);
    if let Some((id, ..)) = exact(true).next() {
        return Some(id.clone());
    }
    let mut theirs = exact(false);
    match (theirs.next(), theirs.next()) {
        (Some((id, ..)), None) => return Some(id.clone()),
        (Some(_), Some(_)) => return None,
        _ => {}
    }
    let want = asked.to_lowercase();
    let mut like = list.iter().filter(|(_, name, _)| name.to_lowercase() == want);
    match (like.next(), like.next()) {
        (Some((id, ..)), None) => Some(id.clone()),
        _ => None,
    }
}

/// Whether the running request may announce (O2): an administrator, signed in or by a key that controls (Home Assistant's); Cratarr's
/// own work as `access::administering` has it, of `accounts`.
fn may_announce(accounts: Option<&cratarr_accounts::serve::accounts::Accounts>, acting: &cratarr_domain::serve::who::Acting) -> bool {
    cratarr_accounts::serve::access::administering(accounts, acting) || matches!(*acting, cratarr_domain::serve::who::Acting::Account { admin: true, scope: cratarr_domain::serve::who::Scope::Control, .. })
}

/// Whether `e` is `user`'s (`first`: the first administrator's name).
pub fn belongs_to(e: &Entry, user: &str, first: Option<&str>) -> bool {
    e.owner.as_deref().or(first) == Some(user)
}

/// Whether the running request comes from away from home (`Who::home`): another user's shared device is theirs to
/// use from home only (the owner, 2026-10-29); its owner uses it from anywhere. Cratarr's own work is at home.
fn away(acting: &cratarr_domain::serve::who::Acting) -> bool {
    matches!(*acting, cratarr_domain::serve::who::Acting::Account { home: false, .. })
}

/// Whether `user` sees player `e` and plays on it, from where the request came from: theirs from anywhere, one shared
/// with everyone (0.9.8) from home only (`Err(Fenced)`), any other not at all (as if there were none).
pub fn reach(e: &Entry, user: &str, first: Option<&str>, away: bool) -> Result<(), ToggleError> {
    if belongs_to(e, user, first) {
        return Ok(());
    }
    match (e.shared, away) {
        (true, false) => Ok(()),
        (true, true) => Err(ToggleError::Fenced),
        (false, _) => Err(ToggleError::Refused(String::new())),
    }
}

/// The player `name` for whose it is to be: made theirs when new; another account's is refused (a name is one
/// player's, and one plays on one's own devices only).
pub fn claim<'a>(entries: &'a mut HashMap<String, Entry>, name: &str, whose: Option<&str>, first: Option<String>) -> Result<&'a mut Entry, ToggleError> {
    if let (Some(user), Some(e)) = (whose, entries.get(name))
        && !belongs_to(e, user, first.as_deref())
    {
        return Err(ToggleError::NameTaken(name.to_string()));
    }
    let e = entries.entry(name.to_string()).or_insert_with(Entry::new);
    if e.owner.is_none() {
        e.owner = whose.map(str::to_string);
    }
    Ok(e)
}

/// How long a player still named as a browser names itself stays known once offline (`PlayOn::expire_generic`).
const GENERIC_IDLE: Duration = Duration::from_secs(3600);

/// Whether a name is one a browser gives itself (lib/playOnTarget's `defaultBrowserName`, "Chrome on Android", with
/// `freeName`'s number when taken: "Chrome on Android 2", and `ownName`'s account when another account holds it: "Chrome on
/// Android (anna)"): no one chose it.
pub fn generic_name(name: &str) -> bool {
    // The account `ownName` adds off first (2026-12-01: one such player stayed listed for weeks, never forgotten).
    let mut base = name.strip_suffix(')').and_then(|n| n.rsplit_once(" (")).map_or(name, |(b, _)| b);
    // Its numbers off, however many a free name was given ("Edge on Windows 3 2 2").
    while let Some((b, _)) = base.rsplit_once(' ').filter(|(_, n)| n.parse::<u32>().is_ok()) {
        base = b;
    }
    let (browser, os) = base.split_once(" on ").map_or((base, None), |(b, o)| (b, Some(o)));
    ["Edge", "Firefox", "Chrome", "Safari", "Browser"].contains(&browser) && os.is_none_or(|o| ["Android", "iOS", "Windows", "Mac", "Linux"].contains(&o))
}

/// A player as seen: a player of a group that does not lead it shows what the group plays, with its own name, reach
/// and volume (decision 0037).
/// A view with whose it is for `user` (`None`: no accounts, everyone's own): `mine`, `shared`, and its owner where
/// it is another's.
/// Where its music went is shown only to one who may reach that player (the owner, 2026-10-30), from where they ask
/// (`away`).
fn whose_view(mut v: PlayerView, entries: &HashMap<String, Entry>, e: &Entry, user: Option<&str>, first: Option<&str>, away: bool) -> PlayerView {
    v.shared = e.shared;
    v.mine = user.is_none_or(|u| belongs_to(e, u, first));
    v.owner = (!v.mine).then(|| e.owner.clone().or_else(|| first.map(str::to_string))).flatten();
    v.moved_to = v.moved_to.filter(|m| user.is_none_or(|u| entries.get(&m.player).is_some_and(|y| reach(y, u, first, away).is_ok())));
    v
}

/// `first`: the first administrator (`PlayOn::first_owner`), whose a player from before accounts is.
fn view_in(entries: &HashMap<String, Entry>, name: &str, with_queue: bool, first: Option<String>) -> Option<PlayerView> {
    let e = entries.get(name)?;
    let own = e.view(name, with_queue);
    let leader = e.leader.as_deref().filter(|l| *l != name).and_then(|l| Some((l, entries.get(l)?)));
    let mut v = match leader {
        Some((l, le)) => PlayerView {
            name: own.name,
            online: own.online,
            link: own.link,
            seen: own.seen,
            volume: own.volume,
            ducked: own.ducked,
            held: own.held,
            output: own.output,
            // What the device is (a Kodi stays one, so it is never made a leader).
            kind: own.kind,
            following: own.following,
            moved_to: own.moved_to,
            ..le.view(l, with_queue)
        },
        None => own,
    };
    v.followers = along::followers_in(entries, name, first);
    Some(v)
}

/// The one PlayOn, for the Cratarr source's players (decision 0032), which plugins cannot be handed.
static INSTANCE: std::sync::OnceLock<Arc<PlayOn>> = std::sync::OnceLock::new();

pub struct PlayOn {
    entries: Mutex<HashMap<String, Entry>>,
    changed: broadcast::Sender<()>,
    /// The queues and owners told to the work below (`queues`).
    queues: tokio::sync::watch::Sender<cratarr_base::app::playon_base::Queues>,
    connections: AtomicU64,
    /// Numbers the webhook POSTs: a receiver drops one older than the last it took.
    seq: AtomicU64,
    pub lib: Arc<cratarr_base::app::library::Library>,
    /// Who signs in, who administers and whose players are whose; none without a server (a test).
    pub accounts: Option<Arc<cratarr_accounts::serve::accounts::Accounts>>,
    settings: Mutex<PlayOnSettings>,
    file: Option<PathBuf>,
    /// The queues, saved after every change (`queues.json`), so a player that comes back without one gets it back.
    queues_file: Option<PathBuf>,
    save: tokio::sync::Notify,
    playlists: Arc<PlaylistService>,
    /// Sync play's measurements, waiting for the players' samples (decision 0037, step 1).
    samples: super::together::Samples,
    /// Where groups' sound is (Snapcast's port, its buffer, the host when another), once Cratarr serves it (0037).
    sync_play: Mutex<Option<(u16, u32, Option<String>)>>,
    /// Counts joins, for who joined longest ago.
    joins: AtomicU64,
    /// The Kodi drivers running (stopped when the settings change).
    kodis: Mutex<Vec<tokio::task::AbortHandle>>,
    /// Cratarr's address on the local network (a Kodi's default `stream_from`).
    lan_base: Mutex<Option<String>>,
    /// Cratarr is stopping: the connections that end now end for that.
    stopping: AtomicBool,
    /// The app, for what a play names (app::play: one way to choose for every play); set once it is made.
    app: std::sync::OnceLock<std::sync::Weak<dyn super::playing_host::PlayingHost>>,
    /// Queue requests (decision 0079), kept in memory for two hours.
    pub requests: super::queue_requests::Requests,
    /// New requests waiting to be told to their leaders as one notice, by leader (decision 0079).
    asked: along::Asked,
}

/// A player's queue as saved, with where it was in it and whether it played.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Saved {
    #[serde(flatten)]
    queue: Queue,
    #[serde(default)]
    entry: Option<String>,
    #[serde(default)]
    position_ms: u64,
    #[serde(default)]
    playing: bool,
    /// When it was last heard (epoch s): a player gone longer than [`PLAY_ON_WITHIN`] gets its queue back paused, after a
    /// restart too. None kept (before 0.15): long ago.
    #[serde(default)]
    heard_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    owner: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    shared: bool,
    /// Its queues left behind (decision 0033, amended).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    kept: Vec<Kept>,
    /// The player it follows, and when it followed (decision 0079).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    following: Option<FollowTarget>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    follow_spans: Vec<(i64, Option<i64>)>,
}

/// The players' saved queues from `queues.json`'s text (decision 0033: a player's queue outlasts a restart), each read on its
/// own: one that will not read (a word no player writes, a field gone) is left out for its player alone and named, so it is
/// logged, never every player's queue lost with it. Err: the file is not a map of players at all.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
fn saved_queues(text: &str) -> serde_json::Result<(HashMap<String, Saved>, Vec<(String, String)>)> {
    let all: serde_json::Map<String, serde_json::Value> = serde_json::from_str(text)?;
    let (mut saved, mut unread) = (HashMap::with_capacity(all.len()), Vec::new());
    for (player, queue) in all {
        match serde_json::from_value::<Saved>(queue) {
            Ok(s) => {
                saved.insert(player, s);
            }
            Err(e) => unread.push((player, e.to_string())),
        }
    }
    Ok((saved, unread))
}

/// The players' saved queues from `file` at start (decision 0033), each player's read on its own (`saved_queues`). Where one
/// was left out, or the file will not read at all, the file is first copied beside it as [`UNREAD_QUEUES`], the latest only
/// (replaced each time, never growing copies): the first save writes only what came back, so without it what was left
/// out would be lost for good. The copy's path is logged with the warning.
fn read_saved_queues(file: &std::path::Path) -> HashMap<String, Saved> {
    let Ok(text) = std::fs::read_to_string(file) else { return HashMap::new() };
    let read = saved_queues(&text);
    let all_read = matches!(&read, Ok((_, unread)) if unread.is_empty());
    let kept = if all_read { String::new() } else { keep_unread(file) };
    match read {
        Ok((saved, unread)) => {
            for (player, error) in &unread {
                tracing::warn!(target: "playon", player, error, kept = kept.as_str(), "a saved queue that cannot be read is left out");
            }
            saved
        }
        Err(e) => {
            let error = e.to_string();
            tracing::error!(target: "playon", error, kept = kept.as_str(), "the saved queues cannot be read");
            HashMap::new()
        }
    }
}

/// Where the saved queues are kept aside when some of them would not read (`read_saved_queues`), beside `queues.json`.
const UNREAD_QUEUES: &str = "queues.unread.json";

/// `file` copied to [`UNREAD_QUEUES`] beside it, replacing the one there: its path, or empty where it could not be (logged).
fn keep_unread(file: &std::path::Path) -> String {
    let aside = file.with_file_name(UNREAD_QUEUES);
    match std::fs::copy(file, &aside) {
        Ok(_) => aside.display().to_string(),
        Err(e) => {
            let error = e.to_string();
            tracing::error!(target: "playon", error, "cannot keep the saved queues aside");
            String::new()
        }
    }
}

/// A queue left behind (decision 0033, amended: queue history), whole: its tracks with their entries, its repeat,
/// Radio and Autoplay, and where it stood (the entry that played, the position, whether it played).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Kept {
    #[serde(flatten)]
    queue: Queue,
    #[serde(default)]
    entry: Option<String>,
    #[serde(default)]
    position_ms: u64,
    #[serde(default)]
    playing: bool,
    /// When it was left (epoch seconds).
    #[serde(default)]
    updated: u64,
}

/// Queues per player, with the one that plays (decision 0033, amended).
pub const QUEUES: usize = 20;
/// A queue's name, at most this many characters.
const QUEUE_NAME_MAX: usize = 100;
/// How many tracks a radio started here plays first (as the page's Autoplay asks at a time).
const RADIO_START: usize = 5;

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// A queue's name when none was given: its album's, else its artist's, else its first track's.
fn name_of(tracks: &[QueueTrack]) -> String {
    let own: Vec<&QueueTrack> = tracks.iter().filter(|t| t.lane.is_none()).collect();
    let own = if own.is_empty() { tracks.iter().collect() } else { own };
    let same = |f: fn(&QueueTrack) -> Option<&String>| {
        let first = own.first().and_then(|t| f(t))?;
        own.iter().all(|t| f(t) == Some(first)).then(|| first.clone())
    };
    same(|t| t.album.as_ref()).or_else(|| same(|t| t.artist.as_ref())).or_else(|| own.first().map(|t| t.name.clone())).unwrap_or_default()
}

/// A player known before a restart, as its saved queue makes it: offline until it connects.
fn entry_of(s: Saved) -> Entry {
    let mut e = Entry::new();
    e.report.index = s.entry.as_deref().and_then(|x| s.queue.at(x)).map_or(-1, |i| i as i64);
    e.report.entry = s.entry;
    e.report.position_ms = s.position_ms;
    e.report.playing = s.playing;
    e.reported = UNIX_EPOCH + Duration::from_secs(s.heard_at);
    e.queue = s.queue;
    if e.queue.id.is_empty() && !e.queue.tracks.is_empty() {
        (e.queue.id, e.queue.name) = (super::queue::new_entry(), name_of(&e.queue.tracks));
    }
    e.owner = s.owner;
    e.shared = s.shared;
    e.kept = s.kept;
    (e.following, e.follow_spans) = (s.following, s.follow_spans);
    e
}

/// A player's queue as it is saved.
fn saved_of(n: &str, e: &Entry) -> Saved {
    let v = e.view(n, false);
    let (queue, owner, kept) = (e.queue.clone(), e.owner.clone(), e.kept.clone());
    let (following, follow_spans) = (e.following.clone(), e.follow_spans.clone());
    let heard_at = e.reported.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    Saved { queue, entry: v.current_entry_id, position_ms: v.position_ms, playing: v.playing, heard_at, owner, shared: e.shared, kept, following, follow_spans }
}

impl PlayOn {
    /// Tests elsewhere: a player's queue as `queues.json` kept it (its JSON as given), known as a restart knows it, and in the file
    /// where there is a data folder (as a copy of an older Cratarr's data holds it).
    #[cfg(any(test, feature = "test-utils"))]
    pub fn keep_for_tests(&self, player: &str, saved: serde_json::Value) {
        let s: Saved = serde_json::from_value(saved).unwrap();
        let mut entries = self.entries();
        entries.insert(player.to_string(), entry_of(s));
        // Written where its folder still is: the process's first Play On (`instance`, what Cratarr's own source reads) may be a test's
        // gone with its folder, before the look or between the look and the write (that test's world ended meanwhile).
        if let Some(file) = self.queues_file.as_ref().filter(|f| f.parent().is_some_and(std::path::Path::exists)) {
            let saved: std::collections::BTreeMap<String, Saved> = entries.iter().map(|(n, e)| (n.clone(), saved_of(n, e))).collect();
            if let Err(e) = cratarr_core::fs::write_private(file, &serde_json::to_string(&saved).unwrap()) {
                assert!(!file.parent().is_some_and(std::path::Path::exists), "{e:#}");
            }
        }
    }

    /// Tests elsewhere: a player's queue as it would be saved, as JSON.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn saved_for_tests(&self, player: &str) -> serde_json::Value {
        let entries = self.entries();
        entries.get(player).map(|e| serde_json::to_value(saved_of(player, e)).unwrap()).unwrap_or(serde_json::Value::Null)
    }

    pub fn new(lib: Arc<cratarr_base::app::library::Library>, playlists: Arc<PlaylistService>, accounts: Option<Arc<cratarr_accounts::serve::accounts::Accounts>>, data_dir: Option<&str>) -> Arc<Self> {
        let file = data_dir.map(|d| PathBuf::from(d).join("players.json"));
        let settings = file.as_deref().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let queues_file = data_dir.map(|d| PathBuf::from(d).join("queues.json"));
        let saved = queues_file.as_deref().map(read_saved_queues).unwrap_or_default();
        // The players known before a restart, offline until they connect, with their queues.
        let entries = saved.into_iter().map(|(name, s)| (name, entry_of(s))).collect();
        let me = Arc::new(Self {
            entries: Mutex::new(entries),
            changed: broadcast::channel(16).0,
            queues: tokio::sync::watch::channel(Default::default()).0,
            connections: AtomicU64::new(0),
            seq: AtomicU64::new(0),
            lib,
            accounts,
            settings: Mutex::new(settings),
            file,
            queues_file,
            save: tokio::sync::Notify::new(),
            playlists,
            samples: super::together::Samples::default(),
            sync_play: Mutex::new(None),
            joins: AtomicU64::new(1),
            kodis: Mutex::new(Vec::new()),
            lan_base: Mutex::new(None),
            stopping: AtomicBool::new(false),
            app: std::sync::OnceLock::new(),
            requests: Default::default(),
            asked: Default::default(),
        });
        // Cratarr's own work, begun with the players (no request's): its loop lists every account's players.
        me.clone().tell_webhooks();
        me.clone().keep_queues();
        me.clone().tell_queues();
        me.start_kodis();
        // The process's first is both `instance` and the players Cratarr's own source reads: one choice, so two made at once (tests'
        // worlds) never leave each a different one.
        if INSTANCE.set(me.clone()).is_ok() {
            cratarr_base::app::playon_base::set_players(me.clone());
        }
        me
    }

    /// The app it is part of, once made: what a play names is chosen through app::play.
    pub fn set_app<H: super::playing_host::PlayingHost>(&self, app: &Arc<H>) {
        let app: std::sync::Weak<dyn super::playing_host::PlayingHost> = Arc::<H>::downgrade(app);
        let _ = self.app.set(app);
    }

    /// Cratarr's address on the local network, as players there reach it (a Kodi streams from it).
    pub fn set_lan_base(self: &Arc<Self>, base: Option<String>) {
        *self.lan_base.lock().unwrap_or_else(|p| p.into_inner()) = base;
        self.start_kodis();
    }

    /// A driver for each Kodi of the settings (the ones before stopped).
    fn start_kodis(self: &Arc<Self>) {
        let base = self.lan_base.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let mut running = self.kodis.lock().unwrap_or_else(|p| p.into_inner());
        for h in running.drain(..) {
            h.abort();
        }
        for mut cfg in self.settings().kodi {
            if cfg.stream_from.trim().is_empty() {
                cfg.stream_from = base.clone().unwrap_or_default();
            }
            if cfg.name.trim().is_empty() || cfg.url.trim().is_empty() || cfg.stream_from.trim().is_empty() {
                continue;
            }
            running.push(cratarr_core::run::spawn(super::kodi::drive(Arc::downgrade(self), cfg)).abort_handle());
        }
    }

    /// A Kodi's driver joins as a player (`app::kodi`), a device of the administrator who added it.
    pub(super) fn connect_kodi(self: &Arc<Self>, name: &str, owner: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> Result<Commands, ToggleError> {
        let commands = self.connect_as(name, PlayerKind::Kodi, None, None, acting)?;
        if let Some(e) = self.entries().get_mut(name) {
            e.owner = owner.map(str::to_string);
        }
        Ok(commands)
    }

    /// A page in a browser joins as a player while it is open (decision 0033; 0031 amended).
    /// `page`: the page's own id (one per tab). A name held now by another page, or by the app or a Kodi, is refused:
    /// two players under one name pushed each other off every few seconds (2026-10-16, two tabs both "Chrome on
    /// Android"). The same page coming back (a reload, a new connection) takes its name back.
    pub fn connect_browser(self: &Arc<Self>, name: &str, page: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> Result<Commands, ToggleError> {
        // Another page of the account's under this name, quiet longer than a heartbeat, is gone (a computer that
        // slept, a page closed without a word): this one takes its place at once (the owner, 2026-10-30: a fast
        // reconnect after waking). One still heard from keeps its name.
        if let Some(e) = self.entries().get(name)
            && e.online()
            && (e.kind != PlayerKind::Browser || (e.page.as_deref() != page && e.heard.elapsed() < QUIET))
        {
            return Err(ToggleError::Refused(format!("{name} is another player's name.")));
        }
        self.connect_as(name, PlayerKind::Browser, page, page, acting)
    }

    /// The app joins as a player (a name a page used before is the app's again); `conn`: the id it gave this
    /// connection (decision 0045).
    pub fn connect_app(self: &Arc<Self>, name: &str, conn: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> Result<Commands, ToggleError> {
        self.connect_as(name, PlayerKind::App, None, conn, acting)
    }

    /// The Play On settings as the page sees them.
    pub fn settings_view(&self) -> PlayOnSettingsView {
        let s = self.settings();
        PlayOnSettingsView {
            webhooks: s.webhooks,
            kodi: s
                .kodi
                .into_iter()
                .map(|k| KodiView { password_set: !k.password.is_empty(), name: k.name, url: k.url, user: k.user, stream_from: k.stream_from })
                .collect(),
            stream_default: self.lan_base.lock().unwrap_or_else(|p| p.into_inner()).clone(),
        }
    }

    /// Sync play, step 1 (decision 0037): every online player that sync plays (`PlayerKind::syncs`) asked what it plays this
    /// moment, and the answers compared at one moment of Cratarr's time.
    pub async fn measure(&self, acting: &cratarr_domain::serve::who::Acting) -> super::together::Measure {
        let id = self.samples.open();
        let syncing = |name: &str| self.entries().get(name).is_some_and(|e| e.kind.syncs());
        let online: Vec<String> = self.list(acting).into_iter().filter(|v| v.online && syncing(&v.name)).map(|v| v.name).collect();
        let asked: Vec<String> = online.into_iter().filter(|n| self.send(n, &Command::Sample { id }).is_ok()).collect();
        self.samples.wait(id, &asked).await
    }

    /// A player's answer to a measurement.
    pub fn sample(&self, name: &str, s: super::together::Sample, acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        valid_name(name)?;
        self.reached(name, acting)?;
        self.samples.answer(name, s);
        Ok(())
    }

    /// The PlayOn of this Cratarr, once it is open. The app holds it (`App::play_on`) and the top hands it to the
    /// routes; this stays for the built-in Cratarr source, which plugins' rules leave without a handle,
    /// and Playing, which is made before it.
    pub fn instance() -> Option<Arc<Self>> {
        INSTANCE.get().cloned()
    }

    /// The player Cratarr itself follows (its own source, 0032): of those online with something loaded, the one
    /// playing, else the one heard from last; else any online one. With its queue. `None` when none is online.
    pub fn followed(&self, acting: &cratarr_domain::serve::who::Acting) -> Option<PlayerView> {
        let (whose, first) = (self.whose(acting), self.first_owner());
        let entries = self.entries();
        let online = entries.iter().filter(|(_, e)| e.online() && whose.as_ref().map(AccountId::as_str).is_none_or(|u| belongs_to(e, u, first.as_deref())));
        let best = online
            .clone()
            .filter(|(_, e)| e.index() >= 0 || e.strays_on().is_some())
            .max_by_key(|(_, e)| (e.report.playing, std::cmp::Reverse(e.at.elapsed())))
            .or_else(|| online.max_by_key(|(_, e)| std::cmp::Reverse(e.heard.elapsed())));
        let mut v = best.and_then(|(n, _)| view_in(&entries, n, true, self.first_owner()));
        drop(entries);
        // Described by Cratarr, not as reported (0.9.6).
        if let Some(v) = v.as_mut() {
            crate::app::describe::fill_view(&self.lib, v);
        }
        v
    }

    /// A short summary of what the players do (track, playing, queue), compared to notice a change cheaply.
    pub fn summary(&self, acting: &cratarr_domain::serve::who::Acting) -> String {
        self.list(acting)
            .iter()
            .map(|p| format!("{}|{}|{}|{}|{}", p.name, p.online, p.index, p.playing, p.queue_version))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Cratarr's ids of a player's track, from its own library (0030); `None` parts when that does not know it.
    fn ids_of(&self, t: Option<&QueueTrack>) -> TrackIds {
        let (Some(t), Some(library)) = (t, self.playlists.library()) else { return TrackIds::default() };
        let library = &library;
        let Some(track) = self.lib.catalogue().track_of_source(&t.source, &t.id) else { return TrackIds::default() };
        match library.song_ids(track) {
            Ok(Some(ids)) => TrackIds { track_id: Some(ids.song_id), album_id: Some(ids.album_id), album_artist: Some(ids.album_artist) },
            _ => TrackIds { track_id: Some(track.served()), ..TrackIds::default() },
        }
    }

    /// Asks the track's own source for its album's id, and tells of the change once it is known.
    fn find_album_id(self: &Arc<Self>, name: &str, t: QueueTrack) {
        let Some(source) = self.lib.connected_sources().into_iter().find(|(id, _)| *id == t.source).map(|(_, s)| s) else { return };
        let (me, name) = (Arc::downgrade(self), name.to_string());
        cratarr_core::run::spawn(async move {
            let Ok(found) = source.track(&t.id).await else { return };
            let (Some(album), Some(me)) = (found.album_id, me.upgrade()) else { return };
            if let Some(e) = me.entries().get_mut(&name) {
                e.album_ids.insert(format!("{}\n{}", t.source, t.id), album);
            }
            me.changed();
        });
    }

    /// A player whose lease runs out goes offline without a word from it: looked at every `WATCH_EVERY`, a schedule on the runner
    /// (SCENARIOS-RN2 RN2.1) the server's start begins, its round a job only where something changed (`domain::rounds::players_due`):
    /// a player gone quiet or back, one in a group quiet past its lease, a following lost.
    pub fn watch_leases(self: &Arc<Self>) {
        let me = Arc::downgrade(self);
        // Each player's being online at the last look.
        let was: Arc<Mutex<HashMap<String, bool>>> = Default::default();
        let due = {
            let was = was.clone();
            move || {
                let (me, was) = (me.upgrade(), was.clone());
                async move {
                    let me = me?;
                    let players = me.watched(&mut was.lock().unwrap_or_else(|p| p.into_inner()));
                    cratarr_domain::rounds::players_due(&players, LEASE.as_secs()).then(|| (WATCH_KIND.to_string(), me))
                }
            }
        };
        let work = move |me: Arc<Self>, _| {
            let was = was.clone();
            async move {
                me.watch_round(&was).await;
                Ok(())
            }
        };
        if let Err(e) = cratarr_runner::runner().every_with(WATCH_KIND, cratarr_runner::When::every(WATCH_EVERY), due, work) {
            tracing::debug!(target: "playon", "the players' leases: {e}");
        }
    }

    /// The players as the watch looks at them now, against `was` (each one's being online at the last look); a player new since then
    /// is noted as it is, one gone is forgotten.
    fn watched(&self, was: &mut HashMap<String, bool>) -> Vec<cratarr_domain::rounds::Player> {
        let entries = self.entries();
        was.retain(|n, _| entries.contains_key(n));
        entries
            .iter()
            .map(|(n, e)| {
                let online = e.online();
                let was_online = match was.get(n) {
                    Some(w) => Some(*w),
                    None => {
                        was.insert(n.clone(), online);
                        None
                    }
                };
                cratarr_domain::rounds::Player { was_online, online, in_group: e.leader.is_some(), following_lost: along::following_lost(&entries, e), quiet_secs: e.heard.elapsed().as_secs() }
            })
            .collect()
    }

    /// One round of the watch: what changed told; one gone quiet ended as such, when last heard from; one in a group past its lease out
    /// of it; a lost following ended; the queue requests pruned.
    async fn watch_round(self: &Arc<Self>, was: &Mutex<HashMap<String, bool>>) {
        let now: HashMap<String, bool> = self.entries().iter().map(|(n, e)| (n.clone(), e.online())).collect();
        let before = std::mem::replace(&mut *was.lock().unwrap_or_else(|p| p.into_inner()), now.clone());
        if now.iter().any(|(n, on)| before.get(n).is_some_and(|w| w != on)) {
            self.changed();
        }
        // Its connection still open but nothing heard for the lease: it ended, gone quiet, when last heard from.
        let quiet: Vec<(String, Option<String>)> = self
            .entries()
            .iter_mut()
            .filter(|(n, e)| before.get(*n) == Some(&true) && now.get(*n) == Some(&false) && e.connection.is_some())
            .map(|(n, e)| {
                e.ended = Some(("gone quiet", SystemTime::now()));
                e.offline_since = SystemTime::now().checked_sub(e.heard.elapsed());
                (n.clone(), e.conn.clone())
            })
            .collect();
        for (n, conn) in quiet {
            tracing::info!(target: "playon", player = n.as_str(), conn = conn.as_deref(), reason = "gone quiet", "connection ended");
        }
        // Gone (its lease over) leaves its group, which plays on; back, it does not join again by itself.
        let gone: Vec<String> = self.entries().iter().filter(|(_, e)| e.leader.is_some() && e.heard.elapsed() >= LEASE).map(|(n, _)| n.clone()).collect();
        for n in gone {
            tracing::info!(target: "playon", player = n.as_str(), reason = "gone quiet", "out of its group");
            // The watch's own round: Cratarr's own work.
            let _ = self.leave(&n, &cratarr_domain::serve::who::Acting::Cratarr).await;
        }
        // Following ends once the player followed, or the follower, has been gone a while (decision 0079).
        self.drop_lost_follows();
        self.requests.prune();
    }

    pub fn entries(&self) -> std::sync::MutexGuard<'_, HashMap<String, Entry>> {
        self.entries.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn changed(&self) {
        let _ = self.changed.send(());
        self.save.notify_one();
    }

    /// Saves the queues after changes (those close together as one), in the background.
    /// Tells the queues and owners (`queues`) now and on every change, the players read as Cratarr's own work reads them, every
    /// account's; the watch woken only where they differ from the last told.
    fn tell_queues(self: Arc<Self>) {
        let mut changes = self.changed.subscribe();
        let me = Arc::downgrade(&self);
        self.tell_queues_now();
        drop(self);
        cratarr_core::run::spawn(async move {
            while !matches!(changes.recv().await, Err(broadcast::error::RecvError::Closed)) {
                let Some(me) = me.upgrade() else { return };
                me.tell_queues_now();
            }
        });
    }

    fn tell_queues_now(&self) {
        use cratarr_base::app::playon_base::{QueueAhead, Queues};
        let acting = cratarr_domain::serve::who::Acting::Cratarr;
        let owners = self.entries().iter().filter_map(|(n, e)| Some((n.clone(), e.owner.clone()?))).collect();
        let playing = self
            .list(&acting)
            .into_iter()
            .filter(|p| p.playing || p.state == "paused")
            .filter_map(|p| Some((self.owner_of(&p.name), self.get(&p.name, &acting)?)))
            .map(|(owner, v)| QueueAhead { owner, index: v.index, tracks: v.queue.unwrap_or_default().into_iter().map(|t| (t.source, t.id)).collect() })
            .collect();
        let now = Queues { owners, first_owner: self.first_owner(), playing };
        self.queues.send_if_modified(|q| {
            if *q == now {
                return false;
            }
            *q = now;
            true
        });
    }

    fn keep_queues(self: Arc<Self>) {
        let Some(file) = self.queues_file.clone() else { return };
        let me = Arc::downgrade(&self);
        drop(self);
        cratarr_core::run::spawn(async move {
            let mut last = String::new();
            loop {
                let Some(notified) = me.upgrade() else { return };
                notified.save.notified().await;
                drop(notified);
                tokio::time::sleep(Duration::from_secs(1)).await;
                let Some(me) = me.upgrade() else { return };
                let saved: std::collections::BTreeMap<String, Saved> = me.entries().iter().map(|(n, e)| (n.clone(), saved_of(n, e))).collect();
                drop(me);
                let Ok(body) = serde_json::to_string(&saved) else { continue };
                if body == last {
                    continue;
                }
                let (f, b) = (file.clone(), body.clone());
                match cratarr_core::run::spawn_blocking(move || cratarr_core::fs::write_private(&f, &b)).await {
                    Ok(Ok(())) => last = body,
                    Ok(Err(e)) => {
                        let error = format!("{e:#}");
                        tracing::error!(target: "playon", error, "cannot save the queues");
                    }
                    Err(e) => {
                        let error = e.to_string();
                        tracing::error!(target: "playon", error, "cannot save the queues");
                    }
                }
            }
        });
    }

    /// Told on every change of a player (the pages' live channel).
    pub fn subscribe(&self) -> broadcast::Receiver<()> {
        self.changed.subscribe()
    }

    /// The queues of the players playing or paused and each player's owner, told on every change (OWN-1 base tier, a notice): what
    /// the look ahead and carry-on read, handed them at the top.
    pub fn queues(&self) -> tokio::sync::watch::Receiver<cratarr_base::app::playon_base::Queues> {
        self.queues.subscribe()
    }

    /// Every player of the running request's account (`whose`) Cratarr has heard of since it started, by name.
    pub fn list(&self, acting: &cratarr_domain::serve::who::Acting) -> Vec<PlayerView> {
        self.list_for(self.whose(acting).as_ref().map(AccountId::as_str), acting)
    }

    /// `user`'s players and those shared with everyone (`None`: every one).
    pub fn list_for(&self, user: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> Vec<PlayerView> {
        self.expire_generic();
        let first = self.first_owner();
        let entries = self.entries();
        // Away from home, others' shared devices are left out: they would only be refused.
        let away = away(acting);
        let mut out: Vec<PlayerView> = entries
            .iter()
            .filter(|(_, e)| user.is_none_or(|u| reach(e, u, first.as_deref(), away).is_ok()))
            .filter_map(|(n, e)| Some(whose_view(view_in(&entries, n, false, self.first_owner())?, &entries, e, user, first.as_deref(), away)))
            .collect();
        drop(entries);
        let PlayOnSettings { delays, grouped, .. } = self.settings();
        for v in &mut out {
            v.delay_ms = delays.get(&v.name).copied().unwrap_or(0);
            v.grouped = grouped.contains(&v.name);
            if v.mine {
                v.queue_requests = self.requests.pending_for(&v.name);
            }
            crate::app::describe::fill_view(&self.lib, v);
        }
        out.sort_by_key(|a| a.name.to_lowercase());
        out
    }

    /// Whether the running request reaches player `name` (`whose`): its own, or one shared with everyone (0.9.8) from
    /// the home network; else it is as if there were none. What Play On does on it, it may do.
    pub fn reached(&self, name: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        let Some(user) = self.whose(acting) else { return Ok(()) };
        let first = self.first_owner();
        match self.entries().get(name).map(|e| reach(e, user.as_str(), first.as_deref(), away(acting))) {
            Some(Err(ToggleError::Refused(_))) => Err(ToggleError::Refused(format!("No player is called {name}."))),
            Some(Err(e)) => Err(e),
            _ => Ok(()),
        }
    }

    /// Whether the running request may hear `leader`'s group as player `name` (decision 0051: "Listening is private",
    /// "Sync play admits only its own players"): `name` plays in that group, and the request reaches it. What a player's
    /// secret is on the sync port, here over HTTP. A signed link reaches every player (`whose`), so a Kodi's goes by its
    /// group alone.
    pub fn hears(&self, leader: &str, name: &str, acting: &cratarr_domain::serve::who::Acting) -> bool {
        self.heard_by(self.whose(acting).as_ref().map(AccountId::as_str), away(acting), leader, name)
    }

    pub fn heard_by(&self, user: Option<&str>, away: bool, leader: &str, name: &str) -> bool {
        let first = self.first_owner();
        self.entries().get(name).is_some_and(|e| e.leader.as_deref() == Some(leader) && user.is_none_or(|u| reach(e, u, first.as_deref(), away).is_ok()))
    }

    /// Whether player `name` is the running request's own, or the request an administrator's: its settings, its log
    /// and its sharing are theirs only. A shared one of another's is refused as one not theirs (it is seen, so it says
    /// so); one not seen at all, as if there were none.
    pub fn owned(&self, name: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        let Some(user) = self.whose(acting) else { return Ok(()) };
        if cratarr_accounts::serve::access::administering(self.accounts.as_deref(), acting) {
            return Ok(());
        }
        let first = self.first_owner();
        match self.entries().get(name) {
            Some(e) if belongs_to(e, user.as_str(), first.as_deref()) => Ok(()),
            Some(e) if e.shared => Err(ToggleError::Forbidden(format!("{name} is another user's: only they change it."))),
            Some(_) => Err(ToggleError::Refused(format!("No player is called {name}."))),
            None => Ok(()),
        }
    }

    /// Shares player `name` with everyone on this Cratarr, or stops (0.9.8): its owner's, or an administrator's, to do.
    pub fn set_shared(&self, name: &str, shared: bool, acting: &cratarr_domain::serve::who::Acting) -> Result<bool, ToggleError> {
        valid_name(name)?;
        self.owned(name, acting)?;
        {
            let mut entries = self.entries();
            let Some(e) = entries.get_mut(name) else { return Err(ToggleError::Refused(format!("No player is called {name}."))) };
            if e.shared == shared {
                return Ok(shared);
            }
            e.shared = shared;
        }
        tracing::info!(target: "playon", player = name, shared, "sharing changed");
        self.save.notify_one();
        self.changed();
        Ok(shared)
    }

    /// Forgets `user`'s player `name` (decision 0051: one's devices, removed): not while it is connected, nor a Kodi
    /// (the Players settings' to remove). `false`: no such player of theirs.
    pub fn forget(&self, name: &str, user: &str) -> Result<bool, ToggleError> {
        let first = self.first_owner();
        let mut entries = self.entries();
        match entries.get(name) {
            Some(e) if belongs_to(e, user, first.as_deref()) => {
                if e.online() {
                    return Err(ToggleError::Refused(format!("{name} is connected: close Cratarr there first.")));
                }
                if e.kind == PlayerKind::Kodi {
                    return Err(ToggleError::Refused(format!("{name} is a Kodi: remove it in Players.")));
                }
            }
            _ => return Ok(false),
        }
        entries.remove(name);
        drop(entries);
        {
            let mut settings = self.settings.lock().unwrap_or_else(|p| p.into_inner());
            settings.delays.remove(name);
            settings.grouped.remove(name);
        }
        tracing::info!(target: "playon", player = name, user, "forgotten");
        self.changed();
        Ok(true)
    }

    /// One player, with its queue.
    /// `name`'s queues left behind, newest first, each with its tracks (source, id): Home's Jump back in, which shows
    /// one that is an album's tracks as that album (the owner, 2026-10-24).
    pub fn left_queues(&self, name: &str, acting: &cratarr_domain::serve::who::Acting) -> Vec<(QueueItem, Vec<(String, String)>)> {
        if self.reached(name, acting).is_err() {
            return Vec::new();
        }
        let entries = self.entries();
        let Some(e) = entries.get(name) else { return Vec::new() };
        e.queues()
            .into_iter()
            .filter(|q| !q.playing)
            .filter_map(|q| {
                let k = e.kept.iter().find(|k| k.queue.id == q.id)?;
                let tracks = k.queue.tracks.iter().map(|t| (t.source.clone(), t.id.clone())).collect();
                Some((q, tracks))
            })
            .collect()
    }

    pub fn get(&self, name: &str, acting: &cratarr_domain::serve::who::Acting) -> Option<PlayerView> {
        self.reached(name, acting).ok()?;
        let entries = self.entries();
        let mut v = whose_view(view_in(&entries, name, true, self.first_owner())?, &entries, entries.get(name)?, self.whose(acting).as_ref().map(AccountId::as_str), self.first_owner().as_deref(), away(acting));
        drop(entries);
        crate::app::describe::fill_view(&self.lib, &mut v);
        if v.mine {
            v.queue_requests = self.requests.pending_for(name);
        }
        Some(PlayerView { delay_ms: self.delay_of(name), ..v })
    }

    /// An app's player, without a connection id (the tests').
    #[cfg(any(test, feature = "test-utils"))]
    pub fn connect(self: &Arc<Self>, name: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<Commands, ToggleError> {
        self.connect_as(name, PlayerKind::App, None, None, acting)
    }

    /// Player `name` made `owner`'s device (the tests').
    #[cfg(any(test, feature = "test-utils"))]
    pub fn own(&self, name: &str, owner: &str) {
        if let Some(e) = self.entries().get_mut(name) {
            e.owner = Some(owner.to_string());
        }
    }

    /// The webhooks the player list is pushed to, nothing written (the tests': `save_settings` keeps them in `players.json`).
    #[cfg(any(test, feature = "test-utils"))]
    pub fn set_webhooks_for_tests(&self, webhooks: Vec<String>) {
        self.settings.lock().unwrap_or_else(|p| p.into_inner()).webhooks = webhooks;
    }

    /// A player connects: the commands for it come out of the returned stream, which closes the connection when it
    /// is dropped (the player went away). A second connection under the same name replaces the first.
    fn connect_as(self: &Arc<Self>, name: &str, kind: PlayerKind, page: Option<&str>, conn: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> Result<Commands, ToggleError> {
        valid_name(name)?;
        let (tx, rx) = mpsc::channel(16);
        let id = self.connections.fetch_add(1, Ordering::Relaxed);
        let replaced = {
            let mut entries = self.entries();
            let e = claim(&mut entries, name, self.whose(acting).as_ref().map(AccountId::as_str), self.first_owner())?;
            let replaced = e.connection.is_some().then(|| e.conn.clone());
            if replaced.is_some() {
                e.ended = Some(("replaced", SystemTime::now()));
            }
            e.connection = Some((id, tx));
            e.conn = conn.map(str::to_string);
            e.kind = kind;
            e.page = page.map(str::to_string);
            e.offline_since = None;
            e.seen = SystemTime::now();
            e.heard = Instant::now();
            e.fresh = true;
            e.giving_back = false;
            replaced
        };
        if let Some(old) = replaced {
            tracing::info!(target: "playon", player = name, conn = old.as_deref(), reason = "replaced", "connection ended");
        }
        tracing::info!(target: "playon", player = name, conn, kind = kind.name(), "connection opened");
        // Its group as Cratarr knows it (none, after it was gone): what it played with before it went is set straight.
        self.tell_group(name);
        self.changed();
        Ok(Commands { rx, play_on: self.clone(), name: name.to_string(), id })
    }

    /// Its connection closed: by the player or the network (Cratarr cannot tell which; the player's own log can).
    fn disconnected(&self, name: &str, id: u64) {
        let mut entries = self.entries();
        let Some(e) = entries.get_mut(name) else { return };
        if e.connection.as_ref().is_some_and(|(c, _)| *c == id) {
            e.connection = None;
            e.offline_since.get_or_insert_with(SystemTime::now);
            let stopping = self.stopping.load(Ordering::Relaxed);
            if !stopping {
                e.ended = Some(("closed", SystemTime::now()));
            }
            let conn = e.conn.clone();
            drop(entries);
            if !stopping {
                tracing::info!(target: "playon", player = name, conn = conn.as_deref(), reason = "closed", "connection ended");
            }
            self.changed();
        }
    }

    /// Cratarr is stopping: each player connected now has its connection end for that (decision 0045).
    pub fn stopping(&self) {
        self.stopping.store(true, Ordering::Relaxed);
        let ended: Vec<(String, Option<String>)> = self
            .entries()
            .iter_mut()
            .filter(|(_, e)| e.connection.is_some())
            .map(|(n, e)| {
                e.ended = Some(("server stopping", SystemTime::now()));
                (n.clone(), e.conn.clone())
            })
            .collect();
        for (n, conn) in ended {
            tracing::info!(target: "playon", player = n.as_str(), conn = conn.as_deref(), reason = "server stopping", "connection ended");
        }
    }

    /// [`PlayOn::report`] on a thread of its own, as the request's account and in its span (0.10.2: the slow answers of
    /// 2026-10-30): a new track's ids (the catalogue's and the library's SQLite) and its listening start (the accounts'
    /// data) wait on locks a slow disk can hold for seconds, and on one of the server's few async threads that held up
    /// every answer. Whole, so its steps and its holds of the players' lock stay as they are.
    pub async fn report_off(self: &Arc<Self>, name: String, report: Report, acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        let (me, span, acting) = (Arc::clone(self), tracing::Span::current(), acting.clone());
        cratarr_core::run::spawn_blocking(move || span.in_scope(|| me.report(&name, report, &acting)))
            .await
            .map_err(|e| ToggleError::Upstream(anyhow::Error::from(e)))?
    }

    /// What a player says it plays. Blocking (its SQLite): from a request, [`PlayOn::report_off`].
    #[expect(clippy::too_many_lines, reason = "over the limit when it was set (decision 0117)")]
    pub fn report(self: &Arc<Self>, name: &str, report: Report, acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        valid_name(name)?;
        let mut entries = self.entries();
        let e = claim(&mut entries, name, self.whose(acting).as_ref().map(AccountId::as_str), self.first_owner())?;
        let before = e.view(name, false);
        let speed_before = e.report.speed_x;
        // The announce channel (0.9.1): each announcement written down once, as it ends, with its timeline.
        if let Some(a) = report.announce.as_ref().filter(|a| a.state != AnnounceState::Playing)
            && e.report.announce.as_ref().is_none_or(|was| was.id != a.id || was.state != a.state)
        {
            tracing::info!(target: "playon", player = name, "{}", a.summary());
        }
        // Local mode (decision 0052): what plays there is kept as said, its volume, output and link with it; Cratarr's
        // queue, the queue given back on a return, and its history are left alone until the app plays Cratarr again.
        if report.mode.as_deref() == Some(DEVICE_MODE) {
            e.seen = SystemTime::now();
            e.heard = Instant::now();
            (e.report.volume, e.report.ducked, e.report.announce) = (report.volume, report.ducked, report.announce.clone());
            (e.report.output, e.report.link, e.report.held) = (report.output.clone(), report.link.clone(), report.held.clone());
            // Playing again, its own music: where its music went before is no longer news.
            if report.playing {
                e.moved_to = None;
            }
            e.device = Some((report, Instant::now()));
            let after = e.view(name, false);
            drop(entries);
            if still(&before) != still(&after) {
                self.changed();
            }
            return Ok(());
        }
        e.device = None;
        // When it last reported, before this report: a player gone longer does not play on by itself.
        let last_heard = std::mem::replace(&mut e.reported, SystemTime::now());
        e.seen = SystemTime::now();
        e.heard = Instant::now();
        // Back without a queue (the app was updated, or killed): it gets its queue back where it was, playing on if it
        // played (the owner's wish, 2026-10-15) and was heard within [`PLAY_ON_WITHIN`] (the owner, 2026-11-04: an app
        // killed while it played stayed "playing" for good, and the next start of it played by itself, in the salon at
        // night), else paused.
        let came_back_empty = std::mem::take(&mut e.fresh) && report.index < 0 && !e.queue.tracks.is_empty() && e.kind != PlayerKind::Kodi;
        let plays_on = before.playing && last_heard.elapsed().is_ok_and(|gone| gone <= PLAY_ON_WITHIN);
        let given = came_back_empty.then(|| (e.queue.tracks.len(), plays_on));
        let give_back = came_back_empty.then(|| e.whole_again(before.index.max(0) as usize, before.position_ms, !plays_on));
        // Back after its music was handed away (its stop could not reach it): still playing that music, it stops now, as
        // it would have then; what was started on it since is its own.
        let stop_moved = e.connection.is_some() && !e.moved.is_empty() && {
            let moved = std::mem::take(&mut e.moved);
            report.entry.as_deref().map_or(report.index >= 0, |x| moved.iter().any(|m| m.entry == x))
        };
        let mut adopted = None;
        // Given its queue back, a player reports from before that queue reaches it (without a version, or with an
        // older one): it says what it held before, nothing, and neither empties Cratarr's queue nor stands for what it
        // plays (the tablet's queue was taken as empty for 0.75 s after its app was updated, 2026-10-17). Its first
        // report with the given version counts again.
        let before_given = e.giving_back && report.version.is_none_or(|v| v < e.told);
        if report.version.is_some_and(|v| v >= e.told) {
            e.giving_back = false;
        }
        // Back without a queue before its command stream is open (an app reports as it starts, and may before it
        // connects): what it says is not taken, and its queue is given back once it is connected (the tablet's was taken
        // as empty at 13:23, 2026-10-19, after its app was updated, and was lost).
        let early_empty = e.connection.is_none() && report.index < 0 && !e.queue.tracks.is_empty() && e.kind != PlayerKind::Kodi;
        if give_back.is_some() {
            e.giving_back = true;
            // Told here already (`send` tells it again): a report between this lock and the send must not count.
            e.told = e.queue.version;
            e.at = Instant::now();
        } else if !before_given && !early_empty {
            // Taken as the player holds it, unless it was made before Cratarr's latest edit reached the player: that edit
            // is on its way, and the player reports again once it has it (no flip back and forth).
            if report.version.is_none_or(|v| v >= e.told) {
                // Another queue (decision 0033, amended): one the player names itself, something new it started, or
                // none at all. The one before is kept as it stood.
                let standing = e.standing();
                let named = report.queue_id.clone().filter(|id| *id != e.queue.id);
                let other = match report.queue.clone().map(|q| e.queue.adopted(q)) {
                    Some(Some(other)) => {
                        adopted = Some((e.queue.tracks.len(), e.queue.version));
                        other
                    }
                    _ => false,
                };
                if named.is_some() || other {
                    e.keep(standing);
                    // Without a name of its own: its Bluetooth device's (a car's), else after its tracks.
                    let given = report.queue_name.clone().filter(|n| !n.trim().is_empty());
                    let unnamed = || report.output.as_ref().and_then(Output::queue_name).unwrap_or_else(|| name_of(&e.queue.tracks));
                    let (id, name) = match named {
                        Some(id) => (id, given.unwrap_or_else(unnamed)),
                        None if e.queue.tracks.is_empty() => (String::new(), String::new()),
                        None => (super::queue::new_entry(), unnamed()),
                    };
                    e.queue.from = (!id.is_empty()).then(|| "player".to_string());
                    (e.queue.id, e.queue.name, e.queue.renamed) = (id, name, false);
                    e.queue.played_on.clear();
                }
                if let Some(r) = report.repeat {
                    e.queue.repeat = r;
                }
                match &report.radio {
                    Some(ReportedRadio::On(on)) => e.queue.radio = *on,
                    // An app from before the amendment: its radio was Autoplay.
                    Some(ReportedRadio::Old(r)) => {
                        e.queue.autoplay = r.on.then(|| {
                            let (mode, albums, restart) = from_old(Some(r.mode));
                            Autoplay { mode, albums, restart, seed: r.seed.clone(), within: r.within.clone() }
                        })
                    }
                    None => {}
                }
                if let Some(b) = report.radio_by {
                    e.queue.radio_by = b;
                }
                if let Some(n) = report.radio_count {
                    e.queue.radio_count = Some(n);
                }
                if let Some(on) = report.skip_favourites {
                    e.queue.skip_favourites = on;
                }
                if let Some(a) = &report.autoplay {
                    e.queue.autoplay = a.clone();
                }
            }
            e.report = Report { queue: None, ..report };
            e.at = Instant::now();
            // Playing again: where its music went before is no longer news (unless what plays is that music, stopped
            // just below).
            if e.report.playing && !stop_moved {
                e.moved_to = None;
            }
            // Where its queue is heard (decision 0033, amended 2026-10-19): this player, through its output.
            if e.report.playing && !e.queue.tracks.is_empty() && e.kind != PlayerKind::Browser {
                let out = e.report.output.clone();
                e.queue.heard(PlayedOn { player: name.to_string(), kind: out.as_ref().map(|o| o.kind.clone()), name: out.and_then(|o| o.name) });
            }
        }
        // It has the latest edit and plays on a track that edit took out: its queue again, and what it says from before that is not
        // judged, as at a return.
        let strays = e.strays_on().map(|t| t.id.clone());
        let brought_back = if e.connection.is_some() && !stop_moved { e.brought_back() } else { None };
        if brought_back.is_some() {
            (e.giving_back, e.told) = (true, e.queue.version);
        }
        let track = e.view(name, false).track;
        let new_track = key(track.as_ref()) != e.ids.0;
        drop(entries);
        if let (Some(c), Some((tracks, playing))) = (give_back, given) {
            tracing::info!(target: "playon", player = name, tracks, playing, "queue given back");
            // Not sent, nothing is on its way: its reports count as they come.
            if self.send(name, &c).is_err()
                && let Some(e) = self.entries().get_mut(name)
            {
                e.giving_back = false;
            }
        }
        if let Some(c) = brought_back {
            tracing::warn!(target: "playon", player = name, track = strays.as_deref(), "{STRAYED}");
            if self.send(name, &c).is_err()
                && let Some(e) = self.entries().get_mut(name)
            {
                e.giving_back = false;
            }
        }
        if let Some((tracks, version)) = adopted {
            tracing::info!(target: "playon", player = name, tracks, version, "queue adopted");
        }
        if stop_moved {
            tracing::info!(target: "playon", player = name, "stopped on its return");
            // Told where the music went while that is still shown (the owner, 2026-10-30: a screen asleep at the
            // handover switches there as it wakes).
            let moved_to = self.entries().get(name).and_then(|e| e.moved_now().map(|m| m.player.clone()));
            let _ = self.send(name, &Command::Stop { moved_to, kept: true });
        }
        // A new track: its ids, looked up outside the lock; its album's id from its own source when it came without one
        // (queued by a page, handed over): Home Assistant finds "this album" by it.
        if new_track {
            let ids = self.ids_of(track.as_ref());
            if let Some(e) = self.entries().get_mut(name) {
                e.ids = (key(track.as_ref()), ids);
            }
            if let Some(t) = track.as_ref().filter(|t| t.album_id.is_none()) {
                self.find_album_id(name, t.clone());
            }
        }
        let after = match self.entries().get(name) {
            Some(e) => e.view(name, false),
            None => return Ok(()),
        };
        // A track begun (decision 0068): told once per change of song on this player, Cratarr's own songs only.
        if after.playing
            && let (Some(user), Some(t)) = (self.whose(acting), after.track.as_ref())
            && t.source == cratarr_core::source::cratarr::KIND.id
        {
            cratarr_listening::app::listening::started(Some(self.lib.playlists_db()), user.as_str(), name, &t.id);
        }
        // A position that moves on as counted is no news; a jump (a seek) is, and so is each step of Tape rewind's way
        // back (0.9.10), which is not counted on.
        let jumped = before.position_ms.abs_diff(after.position_ms) > 2_000;
        // Listening along (decision 0079): a leader's change (its track, play or pause, a seek, its speed) puts each of
        // its followers in line; a follower's own report is checked against its leader.
        let speed_now = self.entries().get(name).and_then(|e| e.report.speed_x);
        if key(before.track.as_ref()) != key(after.track.as_ref()) || before.playing != after.playing || jumped || along::rate(speed_before) != along::rate(speed_now) {
            for f in self.followers_of(name) {
                self.line_up(&f);
            }
        }
        if after.following.is_some() {
            self.check_in_line(name);
        }
        if still(&before) != still(&after) || jumped || after.rewinding {
            self.changed();
        }
        Ok(())
    }

    /// Asks player `name` to do something.
    pub async fn command(&self, name: &str, command: Command, acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        self.answer(name, command, acting).await.map(drop)
    }

    /// As [`PlayOn::command`], answered with the command that undoes it: a `restore` for a shuffle or a clear that changed
    /// what was to come (the order before, by entry), else none.
    pub async fn answer(&self, name: &str, command: Command, acting: &cratarr_domain::serve::who::Acting) -> Result<Option<Command>, ToggleError> {
        // A player's command is a person's, answered while they wait: a Bandcamp album played or named asks as a listed page
        // (OS2, tests/outside_gate.rs).
        let by = cratarr_outside::app::outside::By::listed_page(&self.playlists.outside().map_or_else(cratarr_outside::app::outside::Outside::new, |outside| outside.clone()));
        // A player that follows another (decision 0079): its queue is the leader's, its pause and resume its own.
        let Some(command) = self.along(name, command, acting)? else { return Ok(None) };
        // A new queue (not one taken up again, not a radio): Autoplay armed as its account says (0.9.5).
        let new_queue = matches!(&command, Command::Play { queue_id: None, from, .. } if !from.radio);
        let answer = self.answer_now(name, command, acting, by).await?;
        if new_queue {
            self.arm(name, acting).await;
        }
        Ok(answer)
    }

    /// Autoplay armed for a new queue (0.9.5, the owner): off, and the account's `settings.autoplay` arming it (`arm`
    /// absent: armed; an old `autoplay: null`: not), it is turned on with the account's default mode and albums. Never
    /// turned off; a queue moved or taken up again keeps its own.
    async fn arm(&self, name: &str, acting: &cratarr_domain::serve::who::Acting) {
        let leader = self.leader_of(name).unwrap_or_else(|| name.to_string());
        // Repeat is one of its choices (MORE-8): a queue that repeats has its answer.
        if !self.entries().get(&leader).is_some_and(|e| e.queue.autoplay.is_none() && e.queue.repeat == Repeat::Off) {
            return;
        }
        let Some(user) = self.account_of(&leader) else { return };
        let Some(user_data) = self.playlists.userdata() else { return };
        // ST1.5: the account's settings read off the async workers.
        let (userdata, of) = (user_data.clone(), AccountId::from_raw(user.clone()) /* I2: playing next */);
        let Ok(Ok((_, settings))) = cratarr_core::run::spawn_blocking(move || userdata.settings_of(&of)).await else { return };
        let Some((mode, albums)) = armed(&settings) else { return };
        let auto = Command::Autoplay { mode: AutoplayMode::of(Some(mode)), albums: Some(albums), restart: None, seed: None, within: None };
        if let Err(e) = Box::pin(self.command(&leader, auto, acting)).await {
            tracing::info!(player = %leader, "Autoplay not armed: {e}");
        }
    }

    #[expect(clippy::too_many_lines, reason = "over the limit when it was set (decision 0117)")]
    async fn answer_now(&self, name: &str, command: Command, acting: &cratarr_domain::serve::who::Acting, by: cratarr_outside::app::outside::By) -> Result<Option<Command>, ToggleError> {
        // One's own players only, and only with one's own (decision 0051).
        self.reached(name, acting)?;
        if let Command::Join { to } | Command::Handover { to } = &command {
            self.reached(to, acting)?;
        }
        // An announcement to a player whose music a handover moved goes where the music is now (the owner, 2026-10-30:
        // Home Assistant names its players).
        let moved = matches!(command, Command::Announce { .. }).then(|| self.moved_on(name)).filter(|m| m != name);
        if let Some(m) = &moved {
            self.reached(m, acting)?;
            tracing::info!(target: "playon", player = name, to = m.as_str(), "announcement sent where the music moved");
        }
        let name = moved.as_deref().unwrap_or(name);
        // A command to any player of a group is the group's, played by its leader; its volume stays its own.
        let own = matches!(command, Command::Volume { .. } | Command::Duck | Command::Unduck | Command::Sample { .. } | Command::Join { .. } | Command::Leave);
        let leader = if own { None } else { self.leader_of(name) };
        let name = leader.as_deref().unwrap_or(name);
        let mut started: Option<&'static str> = None;
        // Local mode (decision 0052): steered, not edited. A play (or a queue taken up, or a handover to it) is Cratarr's
        // music again, and the app goes back to it; a stop pauses it, so Cratarr's waiting queue stays.
        let command = if self.entries().get(name).is_some_and(|e| e.device.is_some()) {
            match command {
                Command::Pause | Command::Resume | Command::Toggle { .. } | Command::Next | Command::Previous | Command::Volume { .. } => command,
                // Device music cannot be rendered: a hold there is a plain skip (0074's fallback), the player's to do.
                Command::Wind { .. } | Command::Direction { .. } | Command::Level { .. } => command,
                Command::Duck | Command::Unduck | Command::Sleep { .. } | Command::Seek { .. } | Command::Sample { .. } => command,
                Command::Announce { .. } => command,
                Command::Play { .. } | Command::Queue { .. } | Command::QueueRename { .. } | Command::QueueDelete { .. } => command,
                Command::Stop { .. } => Command::Pause,
                _ => return Err(ToggleError::Refused(OWN_MUSIC.into())),
            }
        } else {
            command
        };
        let command = match command {
            Command::Join { to } => return self.join(name, &to, acting).await.map(|()| None),
            Command::Leave => return self.leave(name, acting).await.map(|()| None),
            Command::Group { .. } => return Err(ToggleError::Refused("A group is made with join and leave.".into())),
            Command::Notice { .. } => return Err(ToggleError::Refused("A notice is Cratarr's own.".into())),
            // Played on one player: the group ends (decision 0037).
            Command::Handover { to } => {
                // The group's other players played this music too: whoever followed them goes with it.
                let also: Vec<String> = self.leader_of(name).map(|l| self.group(&l)).unwrap_or_default().into_iter().filter(|m| m != name && *m != to).collect();
                self.dissolve(name);
                return self.handover(name, &to, &also, acting).await.map(|()| None);
            }
            Command::Queue { played_on: Some(text), .. } => return self.switch_to_played_on(name, &text, acting).await.map(|()| None),
            Command::Queue { id, .. } => return self.switch(name, &id, acting).await.map(|()| None),
            Command::QueueRename { id, name: new } => return self.rename_queue(name, &id, &new).map(|()| None),
            Command::QueueDelete { id } => return self.delete_queue(name, &id).map(|()| None),
            Command::Play { from, tracks, .. } if from.radio => return self.start_radio(name, from, tracks, acting, by).await.map(|()| None),
            Command::Play { from, tracks, mut index, mut position_ms, shuffle, paused, queue_id, queue_name } => {
                // A new queue (decision 0033, amended): what it was started from, kept with it; one taken up again (a
                // handover, a switch) comes with its own id, and keeps what it had.
                if queue_id.is_none() {
                    started = Some(match () {
                        _ if from.playlist.is_some() => "playlist",
                        _ if from.album.is_some() => "album",
                        _ if from.favourites => "favourites",
                        _ if from.library => "library",
                        _ => "tracks",
                    });
                }
                // Chosen as every play is (app::play, cratarr-rules): at most 500 (or the limit asked), in order from the
                // track at `index`, or a shuffle drawn from all of it (then from its first). Shuffled once: no state.
                let how = if shuffle { How::Shuffle } else { How::Play };
                let start = (!shuffle && index > 0).then_some(super::play::Start::Place(index));
                let most = from.limit.unwrap_or(QUEUE_MOST);
                let (tracks, at) = match self.picked(name, &from, how, start.clone(), acting, by.clone()).await? {
                    Some(picked) => picked,
                    None => {
                        let Some(tracks) = tracks else {
                            return Err(ToggleError::Refused("Play what? Give a playlist, an album, the favourites, the library or tracks.".into()));
                        };
                        // A queue taken up again (a handover, a switch) comes as it was; tracks given are picked as any.
                        if queue_id.is_some() { (numbered(tracks), index) } else { picked_from(tracks, how, start, most) }
                    }
                };
                if tracks.is_empty() {
                    return Err(ToggleError::Refused("There is nothing there that can be played.".into()));
                }
                if shuffle {
                    position_ms = 0;
                }
                index = at;
                let tracks = self.named(tracks, by).await;
                // Its name: as given, else the playlist's, else Cratarr's own (the album's title, say).
                // Not a playlist or an album, and the player's sound goes to a Bluetooth device of its own name (a car's):
                // named after that device (decision 0033, amended 2026-10-19).
                let device = (from.album.is_none() && queue_name.is_none() && from.name.is_none())
                    .then(|| self.entries().get(name).and_then(|e| e.report.output.as_ref().and_then(Output::queue_name)))
                    .flatten();
                let queue_name = queue_name.or(from.name).or(from.playlist).or(device).unwrap_or_else(|| match started {
                    Some("favourites") => "Favourites".into(),
                    Some("library") => "Library".into(),
                    _ => name_of(&tracks),
                });
                // A Play replaces the queue (decision 0033, amended 2026-12-14; SCENARIOS-PB PB.1): with a queue playing (a
                // track in it to play from), a new queue in its place, the tracks added by hand to it kept unless the play
                // says `clear` (PB.8; nothing says it where no sheet can show, PB.10), the one it leaves kept as it stood. A
                // queue moved or taken up again comes with its own id and stays a queue of its own.
                let replaces = queue_id.is_none()
                    && !from.whole
                    && self.entries().get(name).is_some_and(|e| e.playing_track().is_some());
                let queue_id = Some(queue_id.unwrap_or_else(super::queue::new_entry));
                let from = PlayFrom { whole: from.whole, replaces, clear: from.clear, ..PlayFrom::default() };
                Command::Play { from, tracks: Some(tracks), index, position_ms, shuffle: false, paused, queue_id, queue_name: Some(queue_name) }
            }
            // By name too (a playlist, an album, the favourites), as `play` takes them: Home Assistant's "add this album".
            Command::Add { from, mut tracks, at, after, how, now } => {
                // Now goes where Play next goes (right after the playing track), and plays.
                let how = if now { Some("next".into()) } else { how };
                let placed = if how.as_deref() == Some("next") { How::Next } else { How::Last };
                tracks.truncate(QUEUE_MOST);
                let tracks = self.picked(name, &from, placed, None, acting, by.clone()).await?.map_or(tracks, |(t, _)| t);
                if tracks.is_empty() {
                    return Err(ToggleError::Refused("Add what? Give tracks, a playlist, an album or the favourites.".into()));
                }
                Command::Add { from: PlayFrom::default(), tracks: self.named(tracks, by).await, at, after, how, now }
            }
            Command::Seek { position_ms: None, percent: Some(p), wind, .. } => {
                let duration = self.entries().get(name).and_then(|e| e.report.duration_ms);
                let Some(d) = duration else { return Err(ToggleError::Refused("The track's length is not known yet.".into())) };
                Command::Seek { position_ms: Some((d as f64 * p.clamp(0.0, 100.0) / 100.0) as u64), percent: None, by_ms: None, wind }
            }
            // On or back from where it is now (as Cratarr reckons it: its last report moved on), never past the start,
            // and short of the end by a second (a seek past it would skip the track).
            Command::Seek { position_ms: None, percent: None, by_ms: Some(by), wind } => {
                let (now, duration) = match self.entries().get(name) {
                    Some(e) => (e.position_now(), e.report.duration_ms),
                    None => return Err(ToggleError::Refused(format!("No player is called {name}."))),
                };
                let mut to = (now as i64 + by).max(0) as u64;
                if let Some(d) = duration {
                    to = to.min(d.saturating_sub(1000));
                }
                Command::Seek { position_ms: Some(to), percent: None, by_ms: None, wind }
            }
            Command::Seek { position_ms: None, percent: None, by_ms: None, .. } => return Err(ToggleError::Refused("Seek where?".into())),
            Command::Announce { url, id } => {
                // Administrators and Home Assistant's key only (O2): any other account at home could have a shared player say
                // anything aloud, or open any address the player reaches.
                if !may_announce(self.accounts.as_deref(), acting) {
                    return Err(ToggleError::Forbidden("Announcing is for administrators and Home Assistant.".into()));
                }
                if !reqwest::Url::parse(url.trim()).is_ok_and(|u| matches!(u.scheme(), "http" | "https")) {
                    return Err(ToggleError::Refused("Announce what? Give the clip's web address (http or https).".into()));
                }
                if self.entries().get(name).is_some_and(|e| matches!(e.kind, PlayerKind::Kodi)) {
                    return Err(ToggleError::Refused(format!("{name} cannot announce: a Kodi plays no clip over its music.")));
                }
                let id = if id.trim().is_empty() { super::queue::new_entry() } else { id };
                let command = Command::Announce { url, id };
                // A group whose leader plays nothing: nothing runs through the leader's chain for its members to hear,
                // so each plays the clip itself (on a player of its own, as one alone does); the leader's is the one
                // reported. A member offline is left out.
                if leader.is_some() && self.entries().get(name).is_some_and(|e| !e.report.playing) {
                    for member in self.group(name).into_iter().filter(|m| m != name) {
                        if let Err(e) = self.send(&member, &command) {
                            tracing::info!(target: "playon", player = member.as_str(), "announce not sent to an idle group's member: {e:?}");
                        }
                    }
                }
                command
            }
            other => other,
        };
        // The queue is edited here first (decision 0033), and the player told the edit by entry.
        let mut entries = self.entries();
        let Some(e) = entries.get_mut(name) else { return Err(ToggleError::Refused(format!("No player is called {name}."))) };
        if !e.online() {
            tracing::warn!(target: "playon", player = name, command = command_name(&command).as_str(), reason = "offline", "command not delivered");
            // A pause or a stop while it is away is kept: back, its queue is given back paused, not playing on
            // (2026-10-30: a laptop started again playing what Home Assistant had paused while it was away).
            if matches!(command, Command::Pause | Command::Stop { .. }) || (matches!(command, Command::Toggle { .. }) && e.report.playing) {
                e.report.playing = false;
                self.save.notify_one();
            }
            return Err(ToggleError::Refused(format!("{name} is not connected.")));
        }
        let leaves = matches!(command, Command::Play { .. } | Command::Stop { .. });
        let standing = if leaves { e.standing() } else { None };
        // Played again: where its music went before is no longer news.
        if matches!(command, Command::Play { .. }) {
            e.moved_to = None;
        }
        let mut queue = e.queue.clone();
        let current = e.reached();
        let start = cratarr_rules::upcoming_start(current, queue.tracks.len());
        // What was to come, for the Undo of a shuffle or a clear.
        let before = matches!(command, Command::Shuffle { on: true } | Command::Clear { .. }).then(|| queue.tracks[start..].to_vec());
        // A jump past the next track moves it first, told as the move it is (SCENARIOS-HP HP2): players apply moves by entry.
        // One to a played track is an add of it again, played now (SCENARIOS-PB PB.14).
        let command = match command {
            Command::Jump { index, entry } => {
                let (moved, jump) = queue.jump_to(entry.as_deref(), index, current)?;
                if let Some(m) = moved {
                    let told = queue.edit_at(m, current)?;
                    Self::tell(e, name, &told, queue.version)?;
                }
                jump
            }
            other => other,
        };
        // Cleared, or its last track out, with nothing to fill it again (MORE-9): what would is turned off first.
        if let Command::Clear { then: Then::Stop } | Command::Remove { then: Then::Stop, .. } = &command {
            let repeat = (queue.repeat == Repeat::All).then_some(Command::Repeat { mode: Repeat::Off });
            let autoplay = queue.autoplay.is_some().then_some(Command::Autoplay { mode: AutoplayMode::Stop, albums: None, restart: None, seed: None, within: None });
            for off in repeat.into_iter().chain(autoplay) {
                let told = queue.edit_at(off, current)?;
                Self::tell(e, name, &told, queue.version)?;
            }
        }
        let told = queue.edit_at(command, current)?;
        Self::tell(e, name, &told, queue.version)?;
        let edited = queue != e.queue;
        if edited {
            e.told = queue.version;
        }
        if leaves {
            // Kept only once a queue took its place, or it stopped (decision 0033, amended).
            if standing.as_ref().is_some_and(|s| s.queue.id != queue.id || queue.tracks.is_empty()) {
                e.keep(standing);
            }
            if queue.tracks.is_empty() {
                (queue.id, queue.name, queue.renamed, queue.from) = (String::new(), String::new(), false, None);
            } else if let Some(kind) = started {
                queue.from = Some(kind.to_string());
            }
            let before = e.kept.len();
            e.kept.retain(|k| k.queue.id != queue.id);
            if e.kept.len() != before {
                e.kept_version += 1;
            }
        }
        let undo = before.filter(|b| !b.is_empty() && queue.tracks.get(start..) != Some(&b[..])).map(|tracks| Command::Restore { tracks });
        // A play and a stop leave the whole queue behind, and the player starts or ends at once: nothing of it is played on.
        if !leaves {
            e.let_go(&queue);
        }
        e.queue = queue;
        drop(entries);
        if edited {
            self.changed();
        }
        Ok(undo)
    }

    /// A command to a player as it is, its queue not edited here (a queue given back, a handover's stop).
    fn send(&self, name: &str, command: &Command) -> Result<(), ToggleError> {
        let mut entries = self.entries();
        let Some(e) = entries.get_mut(name) else { return Err(ToggleError::Refused(format!("No player is called {name}."))) };
        let version = e.queue.version;
        // A queue given back replaces the player's: what it reports from before does not count.
        if matches!(command, Command::Play { .. }) {
            e.told = version;
        }
        Self::tell(e, name, command, version)
    }

    /// Sends a command down a player's connection, with the version of the queue it leaves the player at.
    fn tell(e: &mut Entry, name: &str, command: &Command, version: u64) -> Result<(), ToggleError> {
        let json = serde_json::to_value(cratarr_base::app::playon_base::CommandEvent { command, version }).map_err(anyhow::Error::from)?;
        let what = json["command"].as_str().unwrap_or_default().to_string();
        let Some((_, tx)) = &e.connection else {
            tracing::warn!(target: "playon", player = name, command = what.as_str(), reason = "offline", "command not delivered");
            return Err(ToggleError::Refused(format!("{name} is not connected.")));
        };
        tx.try_send(json.to_string()).map_err(|err| {
            let reason = if matches!(err, mpsc::error::TrySendError::Full(_)) { "too many waiting" } else { "closed" };
            tracing::warn!(target: "playon", player = name, command = what.as_str(), reason, "command not delivered");
            ToggleError::Refused(format!("{name} does not take commands now."))
        })
    }

    /// The queue and position of `from` go to `to`, which plays them, with their entries; `from` stops (decision 0033).
    /// The queue moves on as itself, its id and name with it, and the player it left keeps it as it stood (0033 amended).
    /// What goes with the music (the owner, 2026-10-30): the sleep timer, whoever followed `from` (or the players of
    /// `also`, a group's that played it too), the queue requests waiting on it, its shared visuals, and whom `from`
    /// followed itself. Its stop names `to`, and so does its view a while (`moved_to`): every screen showing it
    /// switches there.
    async fn handover(&self, from: &str, to: &str, also: &[String], acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        tracing::info!(target: "playon", player = from, to, "handover");
        if self.entries().get(from).is_some_and(|e| e.device.is_some()) {
            return Err(ToggleError::Refused(OWN_MUSIC.into()));
        }
        let (queue, index, position_ms, sleep, following) = {
            let entries = self.entries();
            let Some(e) = entries.get(from) else { return Err(ToggleError::Refused(format!("No player is called {from}."))) };
            let v = e.view(from, false);
            (e.queue.clone(), v.index.max(0) as usize, v.position_ms, e.report.sleep, e.following.clone().map(|f| (f, e.follow_away)))
        };
        if queue.tracks.is_empty() {
            return Err(ToggleError::Refused(format!("{from} has nothing to hand over.")));
        }
        let id = if queue.id.is_empty() { super::queue::new_entry() } else { queue.id.clone() };
        let name = if queue.name.is_empty() { name_of(&queue.tracks) } else { queue.name.clone() };
        let play = Command::Play {
            from: PlayFrom::default(),
            tracks: Some(queue.tracks.clone()),
            index,
            position_ms,
            shuffle: false,
            paused: false,
            queue_id: Some(id),
            queue_name: Some(name),
        };
        Box::pin(self.command(to, play, acting)).await?;
        self.settle(to, &queue, acting).await;
        // A sleep timer moves with the music: the time it ends, or the end of the track; the one here is cleared.
        if let Some(s) = sleep.filter(|s| s.at_ms.is_some() || s.end_of_track) {
            let _ = Box::pin(self.command(to, Command::Sleep { at_ms: s.at_ms, end_of_track: s.end_of_track }, acting)).await;
            let _ = Box::pin(self.command(from, Command::Sleep { at_ms: None, end_of_track: false }, acting)).await;
        }
        if let Some(e) = self.entries().get_mut(from) {
            e.moved_to = Some((MovedTo { player: to.to_string(), at: now_ms() }, Instant::now()));
        }
        // Whoever followed it follows the music there, put in line with what plays there now: the track and place
        // just handed over (the player there has not reported it yet).
        let now = queue.tracks.get(index).cloned().map(|t| (t, position_ms, true));
        for p in std::iter::once(from).chain(also.iter().map(String::as_str)) {
            self.follow_moved(p, to, now.clone());
        }
        let leader = self.owner_of(to).unwrap_or_default();
        let requests = self.requests.moved(from, to, &leader);
        if requests > 0 {
            tracing::info!(target: "playon", player = from, to, requests, "queue requests moved");
        }
        if let Some(app) = self.app.get().and_then(std::sync::Weak::upgrade) {
            app.visuals().moved(from, to);
        }
        // The music is on its way there; this one stopping is no reason to fail the handover. One that cannot be told
        // (offline) is stopped here as the stop would have left it, and stopped itself once it is back.
        let stop = Command::Stop { moved_to: Some(to.to_string()), kept: false };
        if Box::pin(self.command(from, stop, acting)).await.is_err() {
            self.stopped_away(from);
        }
        // It followed another's music itself (decision 0079): the player the music went to follows it now, if it
        // may (the stop above ended this one's following).
        if let Some((target, away)) = following {
            let user = self.account_of(to).unwrap_or_default();
            match self.follow(&user, to, target.clone(), away, true) {
                Ok(()) => tracing::info!(target: "playon", player = to, leader = target.player.as_str(), "following moved with the music"),
                Err(e) => {
                    tracing::info!(target: "playon", player = to, leader = target.player.as_str(), "following not moved: {e}");
                    self.notice(&user, &format!("{to} does not follow {}: {e}", target.user));
                }
            }
        }
        self.changed();
        Ok(())
    }

    /// Where player `name`'s music is now: the player a handover moved it to while that is shown, and on from there,
    /// a few moves at most and never round in a circle (a guest's host, an announcement); `name` itself when it moved
    /// nowhere.
    pub fn moved_on(&self, name: &str) -> String {
        let entries = self.entries();
        let mut seen = vec![name.to_string()];
        while seen.len() <= MOVES_FOLLOWED {
            let Some(next) = seen.last().and_then(|n| entries.get(n)).and_then(Entry::moved_now).map(|m| m.player.clone()) else { break };
            if seen.contains(&next) {
                break;
            }
            seen.push(next);
        }
        seen.pop().unwrap_or_else(|| name.to_string())
    }

    /// A queue's settings on the player that takes it up (a handover, a switch): repeat (repeat one too, decision 0033
    /// amended), Radio with its choice and count, favourites in or out, and Autoplay with its seed and bound (decision
    /// 0036, amended). Autoplay last (on turns repeat all off, and both came so). Its queue keeps what it was started
    /// from, and a name the owner gave it.
    async fn settle(&self, to: &str, queue: &Queue, acting: &cratarr_domain::serve::who::Acting) {
        let _ = Box::pin(self.command(to, Command::Repeat { mode: queue.repeat }, acting)).await;
        let radio = Command::Radio {
            on: queue.radio,
            mode: None,
            seed: None,
            within: None,
            by: Some(queue.radio_by),
            count: Some(queue.radio_count().max(1)),
        };
        let _ = Box::pin(self.command(to, radio, acting)).await;
        let _ = Box::pin(self.command(to, Command::SkipFavourites { on: queue.skip_favourites }, acting)).await;
        let auto = match queue.autoplay.clone() {
            Some(a) => Command::Autoplay {
                mode: AutoplayMode::of(Some(a.mode)),
                albums: Some(a.albums),
                restart: Some(a.restart),
                seed: Some(a.seed),
                within: Some(a.within),
            },
            None => Command::Autoplay { mode: AutoplayMode::Stop, albums: None, restart: None, seed: None, within: None },
        };
        let _ = Box::pin(self.command(to, auto, acting)).await;
        let target = self.leader_of(to).unwrap_or_else(|| to.to_string());
        if let Some(e) = self.entries().get_mut(&target)
            && e.queue.id == queue.id
        {
            (e.queue.from, e.queue.renamed, e.queue.played_on) = (queue.from.clone(), queue.renamed, queue.played_on.clone());
        }
    }

    /// The tracks a play or an add names, and the one that plays first: a playlist's, the favourites or the library,
    /// chosen as every play is (app::play: at most 500, or the limit asked; the library's always drawn at random, 100
    /// unless told), or an album's, whole in its order. None when it names none (it brings its tracks).
    async fn picked(&self, name: &str, from: &PlayFrom, how: How, start: Option<super::play::Start>, acting: &cratarr_domain::serve::who::Acting, by: cratarr_outside::app::outside::By) -> Result<Option<(Vec<QueueTrack>, usize)>, ToggleError> {
        use super::play::Collection;
        let (what, how, most) = match () {
            _ if from.album.is_some() => return Ok(own_album(self.playlists.library(), self.playlists.catalogue(), from, by).await?.map(|t| picked_from(t, how, start, from.limit.unwrap_or(QUEUE_MOST)))),
            _ if from.playlist.is_some() => (Collection::Playlist { id: self.playlist_named(from.playlist.as_deref().unwrap_or_default(), acting).await? }, how, from.limit),
            _ if from.favourites => (Collection::Favourites, how, from.limit),
            _ if from.library => (Collection::Library, How::Shuffle, Some(from.limit.unwrap_or(LIBRARY_PICK))),
            _ => return Ok(None),
        };
        let Some(app) = self.app.get().and_then(std::sync::Weak::upgrade) else { return Err(ToggleError::Refused("Cratarr is starting.".into())) };
        let start = if how == How::Shuffle { None } else { start };
        let owner = self.owner_of(name);
        let c = match super::play::choose_with(&*app, None, &what, how, start, most.unwrap_or(QUEUE_MOST), owner.as_deref(), acting).await {
            Ok(c) => c,
            Err(ToggleError::CannotPlay(_)) => return Ok(Some((Vec::new(), 0))),
            Err(e) => return Err(e),
        };
        Ok(Some((c.tracks, c.index)))
    }

    /// Start radio (decision 0036, amended), as the page's "Start radio" does it: Autoplay on, seeded from what the play
    /// names (a playlist, an album, the favourites, tracks) or else from the track that plays, in the player's own
    /// Autoplay mode (Similar at first); its first tracks play as a queue named "Radio: …".
    async fn start_radio(&self, name: &str, from: PlayFrom, tracks: Option<Vec<QueueTrack>>, acting: &cratarr_domain::serve::who::Acting, by: cratarr_outside::app::outside::By) -> Result<(), ToggleError> {
        let seeds = match self.picked(name, &from, How::Play, None, acting, by.clone()).await?.map(|(t, _)| t).or(tracks) {
            Some(t) => t,
            None => self.get(name, acting).and_then(|v| v.track).into_iter().collect(),
        };
        let own = cratarr_core::source::cratarr::KIND.id;
        let seed: Vec<String> = seeds.iter().filter(|t| t.source == own).map(|t| t.id.clone()).collect();
        if seed.is_empty() {
            return Err(ToggleError::Refused("Nothing to start a radio from: play something of the library, or name a playlist or an album.".into()));
        }
        let (mode, albums, skip_favourites) = {
            let entries = self.entries();
            let q = entries.get(name).map(|e| &e.queue);
            let a = q.and_then(|q| q.autoplay.as_ref());
            (a.map(|a| a.mode).unwrap_or_default(), a.is_some_and(|a| a.albums), q.is_some_and(|q| q.skip_favourites))
        };
        let ask = super::radio::NextRequest {
            ask: cratarr_rules::radio::Ask {
                mode: mode.asks(),
                seed: seed.clone(),
                exclude: seed.clone(),
                last: None,
                count: Some(RADIO_START),
                albums,
                by: RadioBy::default(),
                skip_favourites,
                // Its account's "Similar by": a start from Home Assistant or another of Cratarr's own has no listener.
                similar_by: self.account_of(name).and_then(|u| cratarr_base::app::crates_from_radio::similar_by_of(self.lib.playlists_db(), &u)),
                folders: None,
            },
            within: None,
            // Its account's More music choice (0.9.5), as for its "Similar by".
            account: self.account_of(name),
        };
        let Some(app) = self.app.get().and_then(std::sync::Weak::upgrade) else { return Err(ToggleError::Refused("Cratarr is starting.".into())) };
        let first = super::radio::next_with(&*app, ask, acting, by).await?.tracks;
        if first.is_empty() {
            return Err(ToggleError::Refused("Nothing like it was found.".into()));
        }
        let title = from.name.clone().or(from.playlist.clone()).unwrap_or_else(|| name_of(&seeds));
        // Set before the play: a play of Autoplay's tracks only keeps its seed.
        let auto = Command::Autoplay { mode: AutoplayMode::of(Some(mode)), albums: Some(albums), restart: Some(false), seed: Some(seed), within: Some(None) };
        Box::pin(self.command(name, auto, acting)).await?;
        let play = Command::Play {
            from: PlayFrom { name: Some(format!("Radio: {title}")), ..PlayFrom::default() },
            tracks: Some(first),
            index: 0,
            position_ms: 0,
            shuffle: false,
            paused: false,
            queue_id: None,
            queue_name: None,
        };
        Box::pin(self.command(name, play, acting)).await?;
        let target = self.leader_of(name).unwrap_or_else(|| name.to_string());
        if let Some(e) = self.entries().get_mut(&target) {
            e.queue.from = Some("radio".into());
        }
        Ok(())
    }

    /// Queue history (decision 0033, amended): the player takes up its queue `id` where it was left, playing if it
    /// played, else paused there; the one it leaves is kept as it stood.
    async fn switch(&self, name: &str, id: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        let kept = {
            let entries = self.entries();
            let Some(e) = entries.get(name) else { return Err(ToggleError::Refused(format!("No player is called {name}."))) };
            if !id.is_empty() && e.queue.id == id {
                return Ok(());
            }
            e.kept.iter().find(|k| k.queue.id == id).cloned()
        };
        let Some(k) = kept else { return Err(ToggleError::Refused("That queue is not kept.".into())) };
        let index = k.entry.as_deref().and_then(|x| k.queue.at(x)).unwrap_or(0);
        let play = Command::Play {
            from: PlayFrom { whole: true, ..PlayFrom::default() },
            tracks: Some(k.queue.tracks.clone()),
            index,
            position_ms: k.position_ms,
            shuffle: false,
            paused: !k.playing,
            queue_id: Some(k.queue.id.clone()),
            queue_name: Some(k.queue.name.clone()),
        };
        Box::pin(self.command(name, play, acting)).await?;
        self.settle(name, &k.queue, acting).await;
        tracing::info!(target: "playon", player = name, queue = k.queue.name.as_str(), "queue taken up again");
        self.changed();
        Ok(())
    }

    /// Queue history by where it was heard (decision 0033, amended 2026-10-19): the newest queue heard on an output or
    /// player `text` names, from this player's list, else from the same account's other players' lists (newest left
    /// first). Played here from where it stood.
    async fn switch_to_played_on(&self, name: &str, text: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(ToggleError::Refused("Played on what?".into()));
        }
        let found = {
            let entries = self.entries();
            let Some(me) = entries.get(name) else { return Err(ToggleError::Refused(format!("No player is called {name}."))) };
            let heard = |k: &&Kept| k.queue.played_on.iter().any(|p| p.named(text));
            let first = self.first_owner();
            let mine = |e: &Entry| e.owner.as_deref().or(first.as_deref()) == me.owner.as_deref().or(first.as_deref());
            me.kept.iter().find(heard).cloned().or_else(|| {
                entries.iter().filter(|(n, e)| n.as_str() != name && mine(e)).flat_map(|(_, e)| e.kept.iter().filter(heard)).max_by_key(|k| k.updated).cloned()
            })
        };
        let Some(k) = found else { return Err(ToggleError::Refused(format!("No queue played on {text}."))) };
        let index = k.entry.as_deref().and_then(|x| k.queue.at(x)).unwrap_or(0);
        let play = Command::Play {
            from: PlayFrom { whole: true, ..PlayFrom::default() },
            tracks: Some(k.queue.tracks.clone()),
            index,
            position_ms: k.position_ms,
            shuffle: false,
            paused: false,
            queue_id: Some(k.queue.id.clone()),
            queue_name: Some(k.queue.name.clone()),
        };
        Box::pin(self.command(name, play, acting)).await?;
        self.settle(name, &k.queue, acting).await;
        tracing::info!(target: "playon", player = name, queue = k.queue.name.as_str(), played_on = text, "queue taken up again");
        self.changed();
        Ok(())
    }

    /// Queue history: queue `id` (the one that plays too) renamed; kept then until deleted.
    fn rename_queue(&self, name: &str, id: &str, new: &str) -> Result<(), ToggleError> {
        let new: String = new.trim().chars().take(QUEUE_NAME_MAX).collect();
        if new.is_empty() {
            return Err(ToggleError::Refused("A queue needs a name.".into()));
        }
        let mut entries = self.entries();
        let Some(e) = entries.get_mut(name) else { return Err(ToggleError::Refused(format!("No player is called {name}."))) };
        let queue = if !id.is_empty() && e.queue.id == id {
            &mut e.queue
        } else if let Some(k) = e.kept.iter_mut().find(|k| k.queue.id == id) {
            &mut k.queue
        } else {
            return Err(ToggleError::Refused("That queue is not kept.".into()));
        };
        (queue.name, queue.renamed) = (new, true);
        e.kept_version += 1;
        drop(entries);
        self.changed();
        Ok(())
    }

    /// Queue history: queue `id` out of the list; not the one that plays (switch to another first).
    fn delete_queue(&self, name: &str, id: &str) -> Result<(), ToggleError> {
        let mut entries = self.entries();
        let Some(e) = entries.get_mut(name) else { return Err(ToggleError::Refused(format!("No player is called {name}."))) };
        if !id.is_empty() && e.queue.id == id {
            return Err(ToggleError::Refused("That queue plays: switch to another first.".into()));
        }
        let before = e.kept.len();
        e.kept.retain(|k| k.queue.id != id);
        if e.kept.len() == before {
            return Err(ToggleError::Refused("That queue is not kept.".into()));
        }
        e.kept_version += 1;
        drop(entries);
        self.changed();
        Ok(())
    }

    /// The tracks `name` may still play of a queue handed away while it was out of reach, until its first report judges them.
    pub(super) fn moved_unheard(&self, name: &str) -> Vec<QueueTrack> {
        self.entries().get(name).map(|e| e.moved.clone()).unwrap_or_default()
    }

    /// A player the music was handed away from without its knowing: its queue emptied here, as a stop does, so it is
    /// not given back when the player returns without one; the entries that moved kept, to stop it should it still
    /// play one of them.
    fn stopped_away(&self, name: &str) {
        let mut entries = self.entries();
        let Some(e) = entries.get_mut(name) else { return };
        e.moved = e.queue.tracks.iter().filter(|t| !t.entry.is_empty()).cloned().collect();
        let standing = e.standing();
        e.keep(standing);
        if e.queue.edit_at(Command::Stop { moved_to: None, kept: false }, None).is_ok() {
            e.told = e.queue.version;
        }
        (e.queue.id, e.queue.name, e.queue.renamed, e.queue.from) = (String::new(), String::new(), false, None);
        e.report = Report { index: -1, volume: e.report.volume, ducked: e.report.ducked, ..Report::default() };
        e.at = Instant::now();
        drop(entries);
        tracing::info!(target: "playon", player = name, "stopped while offline");
        self.changed();
    }

    /// Cratarr serves groups' sound (decision 0037): on Snapcast's `port` (on `host`, when the players reach it on
    /// another host than Cratarr's pages), played `buffer_ms` after it is stamped.
    pub fn serve_sync_play(&self, port: u16, buffer_ms: u32, host: Option<String>) {
        *self.sync_play.lock().unwrap_or_else(|p| p.into_inner()) = Some((port, buffer_ms, host));
    }

    /// The host players reach sync play on, changed in Settings (0.9.8): the same port, the new host.
    pub fn set_sync_host(&self, host: Option<String>) {
        if let Some(s) = self.sync_play.lock().unwrap_or_else(|p| p.into_inner()).as_mut() {
            s.2 = host;
        }
    }

    fn sync_play(&self) -> Option<(u16, u32, Option<String>)> {
        self.sync_play.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    /// The leader of the group `name` plays in (itself when it leads); `None` when it plays alone.
    pub fn leader_of(&self, name: &str) -> Option<String> {
        self.entries().get(name).and_then(|e| e.leader.clone())
    }

    /// The players of `leader`'s group, the longest-joined first (the leader among them).
    fn group(&self, leader: &str) -> Vec<String> {
        let entries = self.entries();
        let mut players: Vec<(u64, String)> =
            entries.iter().filter(|(_, e)| e.leader.as_deref() == Some(leader)).map(|(n, e)| (e.joined, n.clone())).collect();
        players.sort();
        players.into_iter().map(|(_, n)| n).collect()
    }

    /// Tells a player the group it plays in (none: alone), as Cratarr knows it.
    fn tell_group(&self, name: &str) {
        let (port, buffer_ms, host) = self.sync_play().unwrap_or((crate::snapcast::PORT, crate::snapcast::BUFFER_MS, None));
        let leader = self.leader_of(name);
        let secret = self.entries().get(name).map(|e| e.secret.clone()).unwrap_or_default();
        let _ = self.send(name, &Command::Group { leader, host, port, buffer_ms, secret });
    }

    /// `name` plays with `to`'s group, which `to` leads when it plays in none (decision 0037). Out of any group it
    /// played in first.
    async fn join(&self, name: &str, to: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        if self.sync_play().is_none() {
            return Err(ToggleError::Refused("Sync play is not served here.".into()));
        }
        let leader = {
            let entries = self.entries();
            for n in [name, to] {
                let Some(e) = entries.get(n) else { return Err(ToggleError::Refused(format!("No player is called {n}."))) };
                if !e.online() {
                    return Err(ToggleError::Refused(format!("{n} is not connected.")));
                }
            }
            let leader = entries.get(to).and_then(|e| e.leader.clone()).unwrap_or_else(|| to.to_string());
            // A Kodi or a page in a browser follows, never leads (the owner): its sound cannot be sent on. It listens
            // to the group's sound over HTTP (`snapcast::listen`).
            if entries.get(&leader).is_some_and(|e| e.kind != PlayerKind::App) {
                return Err(ToggleError::Refused(format!("{leader} cannot lead a group: play on another player and add {leader} to it.")));
            }
            leader
        };
        if name == leader || self.leader_of(name).as_deref() == Some(leader.as_str()) {
            return Ok(());
        }
        if self.leader_of(name).is_some() {
            self.leave(name, acting).await?;
        }
        let newly_leads = {
            let mut entries = self.entries();
            let n = self.joins.fetch_add(2, Ordering::Relaxed);
            let newly = entries.get_mut(&leader).filter(|l| l.leader.is_none()).map(|l| {
                l.leader = Some(leader.clone());
                l.joined = n;
            });
            if let Some(e) = entries.get_mut(name) {
                e.leader = Some(leader.clone());
                e.joined = n + 1;
            }
            newly.is_some()
        };
        tracing::info!(target: "playon", player = name, leader = leader.as_str(), "joined a group");
        self.mark_grouped(&[name, leader.as_str()]).await;
        if newly_leads {
            self.tell_group(&leader);
        }
        self.tell_group(name);
        self.changed();
        Ok(())
    }

    /// `name` plays alone again. A leader's music goes on with the others, the longest-joined leading (a handover, as
    /// decision 0033's); the last one left plays alone.
    #[expect(clippy::excessive_nesting, reason = "over the limit when it was set (decision 0117)")]
    async fn leave(&self, name: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        let Some(leader) = self.leader_of(name) else { return Ok(()) };
        if let Some(e) = self.entries().get_mut(name) {
            e.leader = None;
        }
        self.tell_group(name);
        let rest = self.group(&leader);
        tracing::info!(target: "playon", player = name, leader = leader.as_str(), "left its group");
        if leader == name {
            // The longest-joined of the app's players leads on; with none (Kodis only), the first plays alone.
            let apps: Vec<String> = {
                let entries = self.entries();
                rest.iter().filter(|n| entries.get(*n).is_some_and(|e| e.kind == PlayerKind::App)).cloned().collect()
            };
            let next = apps.first().or(rest.first()).cloned();
            if let Some(next) = next.as_ref() {
                let alone = rest.len() == 1 || apps.is_empty();
                {
                    let mut entries = self.entries();
                    for n in &rest {
                        if let Some(e) = entries.get_mut(n) {
                            e.leader = (!alone).then(|| next.clone());
                        }
                    }
                }
                for n in &rest {
                    self.tell_group(n);
                }
                let _ = self.handover(name, next, &[], acting).await;
            }
        } else if rest.len() == 1 {
            // Only the leader left: it plays alone.
            if let Some(e) = self.entries().get_mut(&leader) {
                e.leader = None;
            }
            self.tell_group(&leader);
        }
        self.changed();
        Ok(())
    }

    /// The group `name` plays in ends: everyone in it plays alone (its music stays with the leader).
    fn dissolve(&self, name: &str) {
        let Some(leader) = self.leader_of(name) else { return };
        let players = self.group(&leader);
        {
            let mut entries = self.entries();
            for n in &players {
                if let Some(e) = entries.get_mut(n) {
                    e.leader = None;
                }
            }
        }
        for n in &players {
            self.tell_group(n);
        }
        self.changed();
    }

    /// Tracks sent by their ids only (a page sends a playlist's ids and looks their names up later) get their title,
    /// artist and album from the catalogue, so the player, the pages and Home Assistant all show them; a Bandcamp
    /// preview from its album's page (decision 0071).
    async fn named(&self, mut tracks: Vec<QueueTrack>, by: cratarr_outside::app::outside::By) -> Vec<QueueTrack> {
        let bc = cratarr_outside::bandcamp_ids::SOURCE;
        if tracks.iter().all(|t| !t.name.is_empty()) {
            return tracks;
        }
        for t in tracks.iter_mut().filter(|t| t.source == bc && t.name.is_empty()) {
            if let Some(d) = crate::app::describe::bandcamp(self.playlists.catalogue(), self.playlists.userdata(), &t.id, by.clone()).await {
                (t.name, t.artist, t.album, t.album_id) = (d.track.name, d.track.artist, d.track.album, d.track.album_id);
                t.duration_secs = t.duration_secs.or(d.track.duration_secs);
            }
        }
        if tracks.iter().all(|t| !t.name.is_empty() || t.source == bc) {
            return tracks;
        }
        let (cat, sent) = (self.lib.catalogue(), tracks.clone());
        let named = cratarr_core::run::spawn_blocking(move || {
            let mut tracks = tracks;
            let mut by_source: HashMap<String, Vec<usize>> = HashMap::new();
            for (i, t) in tracks.iter().enumerate().filter(|(_, t)| t.name.is_empty() && t.source != bc) {
                by_source.entry(t.source.clone()).or_default().push(i);
            }
            for (source, at) in by_source {
                let ids: Vec<String> = at.iter().map(|&i| tracks[i].id.clone()).collect();
                let Ok(rows) = cat.source_rows(&source, &ids) else { continue };
                for (&i, r) in at.iter().zip(rows) {
                    let t = &mut tracks[i];
                    t.name = r.title.unwrap_or_default();
                    t.artist = t.artist.take().or(r.artist);
                    t.album = t.album.take().or(r.album);
                }
            }
            tracks
        })
        .await;
        named.unwrap_or(sent)
    }

    /// The playlist a name means, as its id, which Play On then asks for (X6: ids are `pl-<hex>` since 0.16, and Home Assistant
    /// plays playlists by their spoken names): among the asking account's own playlists and those others share (`reach`'s), as
    /// `named_in` finds it ("Restaurant de Lift" for "Restaurant De Lift").
    pub async fn playlist_named(&self, playlist: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<String, ToggleError> {
        let list: Vec<(String, String, bool)> = self.playlists.view(None, acting).await?.into_iter().map(|p| (p.id, p.name, p.mine)).collect();
        named_in(&list, playlist).ok_or(ToggleError::UnknownPlaylist)
    }

    pub fn settings(&self) -> PlayOnSettings {
        self.settings.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    pub async fn save_settings(self: &Arc<Self>, draft: PlayOnSettings, acting: &cratarr_domain::serve::who::Acting) -> Result<PlayOnSettingsView, ToggleError> {
        let Some(file) = self.file.clone() else { return Err(ToggleError::SettingsReadOnly) };
        let mut webhooks = Vec::new();
        for w in draft.webhooks.iter().map(|w| w.trim()).filter(|w| !w.is_empty()) {
            if !(w.starts_with("http://") || w.starts_with("https://")) || reqwest::Url::parse(w).is_err() {
                return Err(ToggleError::BadSettings(format!("{w} is not a web address (http:// or https://)")));
            }
            webhooks.push(w.to_string());
        }
        let before = self.settings();
        let mut kodi: Vec<super::kodi::KodiConfig> = Vec::new();
        for k in draft.kodi {
            let name = k.name.trim().to_string();
            valid_name(&name)?;
            let url = k.url.trim().to_string();
            if !(url.starts_with("http://") || url.starts_with("https://")) || reqwest::Url::parse(&url).is_err() {
                return Err(ToggleError::BadSettings(format!("{url} is not Kodi's web address (http://host:8080)")));
            }
            let stream_from = k.stream_from.trim().trim_end_matches('/').to_string();
            if !stream_from.is_empty() && reqwest::Url::parse(&stream_from).is_err() {
                return Err(ToggleError::BadSettings(format!("{stream_from} is not an address")));
            }
            if kodi.iter().any(|o| o.name == name) {
                return Err(ToggleError::BadSettings(format!("two Kodis are called {name}")));
            }
            let was = before.kodi.iter().find(|o| o.name == name);
            let password = if k.password.is_empty() { was.map(|o| o.password.clone()).unwrap_or_default() } else { k.password };
            // Whose device it is: as it was, else the administrator's who adds it.
            let owner = was.and_then(|o| o.owner.clone()).or_else(|| self.whose(acting).map(|a| a.to_string()) /* I2: playing next */);
            kodi.push(super::kodi::KodiConfig { name, url, user: k.user.trim().to_string(), password, stream_from, owner });
        }
        let saved = PlayOnSettings { webhooks, delays: before.delays, grouped: before.grouped, kodi };
        let body = serde_json::to_string_pretty(&saved).map_err(anyhow::Error::from)?;
        cratarr_core::run::spawn_blocking(move || cratarr_core::fs::write_private(&file, &body)).await.map_err(|e| anyhow::anyhow!("{e}"))??;
        *self.settings.lock().unwrap_or_else(|p| p.into_inner()) = saved;
        self.start_kodis();
        self.changed();
        Ok(self.settings_view())
    }

    /// The account a player is a device of (the first administrator for one from before accounts).
    pub fn owner_of(&self, name: &str) -> Option<String> {
        self.entries().get(name).and_then(|e| e.owner.clone()).or_else(|| self.first_owner())
    }

    /// Forgets the players still named as a browser names itself (`generic_name`) that have been offline for
    /// `GENERIC_IDLE` (the owner, 2026-10-24: "a rather short expiration time after becoming idle", under the hood too):
    /// their queue, delay and group mark with them, as `forget` does. A Kodi, or a player given a name, stays.
    fn expire_generic(&self) {
        let now = SystemTime::now();
        let gone: Vec<String> = {
            let mut entries = self.entries();
            let gone: Vec<String> = entries
                .iter()
                .filter(|(n, e)| {
                    !e.online()
                        && e.kind != PlayerKind::Kodi
                        && generic_name(n)
                        && now.duration_since(e.offline_since.unwrap_or(e.seen)).is_ok_and(|idle| idle >= GENERIC_IDLE)
                })
                .map(|(n, _)| n.clone())
                .collect();
            for n in &gone {
                entries.remove(n);
            }
            gone
        };
        if gone.is_empty() {
            return;
        }
        {
            let mut settings = self.settings.lock().unwrap_or_else(|p| p.into_inner());
            for n in &gone {
                settings.delays.remove(n);
                settings.grouped.remove(n);
            }
        }
        tracing::info!(target: "playon", players = ?gone, "generically named players forgotten, offline too long");
        self.changed();
    }

    /// Players that have now been in a group, kept in `players.json` (when there is one) the first time.
    async fn mark_grouped(&self, names: &[&str]) {
        let saved = {
            let mut settings = self.settings.lock().unwrap_or_else(|p| p.into_inner());
            let mut new = false;
            for n in names {
                new |= settings.grouped.insert(n.to_string());
            }
            new.then(|| settings.clone())
        };
        let (Some(saved), Some(file)) = (saved, self.file.clone()) else { return };
        let Ok(body) = serde_json::to_string_pretty(&saved) else { return };
        if let Err(e) = cratarr_core::run::spawn_blocking(move || cratarr_core::fs::write_private(&file, &body)).await.map_err(anyhow::Error::from).and_then(|r| r) {
            tracing::warn!(target: "playon", "the grouped players were not kept: {e:#}");
        }
    }

    /// A player's speaker delay (ms).
    pub fn delay_of(&self, name: &str) -> u16 {
        self.settings.lock().unwrap_or_else(|p| p.into_inner()).delays.get(name).copied().unwrap_or(0)
    }

    /// Sets a player's speaker delay (0 to [`MAX_DELAY_MS`]); heard at once in a group. Saved in `players.json` when
    /// there is one.
    pub async fn set_delay(&self, name: &str, ms: u16, acting: &cratarr_domain::serve::who::Acting) -> Result<u16, ToggleError> {
        valid_name(name)?;
        self.owned(name, acting)?;
        // A Kodi's delay is its own buffering too: up to the group's whole buffer.
        let kodi = self.entries().get(name).is_some_and(|e| e.kind == PlayerKind::Kodi);
        let ms = ms.min(if kodi { crate::snapcast::BUFFER_MS as u16 } else { MAX_DELAY_MS });
        let saved = {
            let mut settings = self.settings.lock().unwrap_or_else(|p| p.into_inner());
            if ms == 0 {
                settings.delays.remove(name);
            } else {
                settings.delays.insert(name.to_string(), ms);
            }
            settings.clone()
        };
        if let Some(file) = self.file.clone() {
            let body = serde_json::to_string_pretty(&saved).map_err(anyhow::Error::from)?;
            cratarr_core::run::spawn_blocking(move || cratarr_core::fs::write_private(&file, &body)).await.map_err(|e| anyhow::anyhow!("{e}"))??;
        }
        self.changed();
        Ok(ms)
    }

    /// POSTs the player list to every webhook after each change (changes close together go out as one).
    fn tell_webhooks(self: Arc<Self>) {
        let mut rx = self.changed.subscribe();
        let me = Arc::downgrade(&self);
        drop(self);
        cratarr_core::run::spawn(async move {
            // Never a redirect (O1).
            let http = cratarr_core::app::reach::lan_client().timeout(WEBHOOK_TIMEOUT).build().expect("a plain client builds");
            // Each webhook's failures in a row, so the log shows when a bad spell began, why, and when it ended.
            let mut failing: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
            loop {
                // Behind (more changes than the channel holds) is a change too; closed is Cratarr stopping.
                if let Err(broadcast::error::RecvError::Closed) = rx.recv().await {
                    return;
                }
                tokio::time::sleep(SETTLE).await;
                while rx.try_recv().is_ok() {}
                let Some(me) = me.upgrade() else { return };
                // Home Assistant's: its key acts for the first administrator, whose players these are (decision 0051);
                // every one while signing in is off.
                let reach = me.playlists.accounts().filter(|accounts| accounts.sign_in_required()).and_then(|accounts| accounts.users.owner());
                let (hooks, players) = (me.settings().webhooks, me.list_for(reach.as_deref(), &cratarr_domain::serve::who::Acting::Cratarr));
                let seq = me.seq.fetch_add(1, Ordering::Relaxed) + 1;
                drop(me);
                if hooks.is_empty() {
                    continue;
                }
                let body = serde_json::json!({ "seq": seq, "players": players });
                for url in hooks {
                    let started = std::time::Instant::now();
                    let sent = http.post(&url).json(&body).send().await.and_then(|r| r.error_for_status());
                    if let Err(e) = sent {
                        let n = failing.entry(url.clone()).or_insert(0);
                        *n += 1;
                        let (hook, e) = (hook_shown(&url), e.without_url());
                        tracing::warn!("Play On webhook {hook} failed after {} ms ({n} in a row): {}", started.elapsed().as_millis(), causes(&e));
                    } else if let Some(n) = failing.remove(&url) {
                        tracing::info!("Play On webhook {} answers again, after {n} failures", hook_shown(&url));
                    }
                }
            }
        });
    }
}

/// A Play On webhook as a log line names it: the address's scheme, host and port, never its path, whose webhook id is the
/// hook's only credential (the audit of 0.18.8, L1).
fn hook_shown(url: &str) -> String {
    match reqwest::Url::parse(url) {
        Ok(u) if u.has_host() => u.origin().ascii_serialization(),
        _ => "a webhook (no valid address)".to_string(),
    }
}

/// An error with each of its causes. reqwest's own message leaves them out: a refused connection, a timeout and a name
/// not found all read "error sending request for url".
fn causes(e: &dyn std::error::Error) -> String {
    let mut out = e.to_string();
    let mut cause = e.source();
    while let Some(c) = cause {
        out.push_str(": ");
        out.push_str(&c.to_string());
        cause = c.source();
    }
    out
}

/// What the Snapcast server asks of Play On (decision 0037).
impl crate::snapcast::Groups for PlayOn {
    fn leader_of(&self, player: &str) -> Option<String> {
        PlayOn::leader_of(self, player)
    }

    fn latency_of(&self, player: &str) -> i32 {
        i32::from(self.delay_of(player))
    }

    fn admits(&self, player: &str, secret: &str) -> bool {
        self.entries().get(player).is_some_and(|e| !secret.is_empty() && same(e.secret.as_bytes(), secret.as_bytes()))
    }

    fn volume_of(&self, player: &str) -> u8 {
        self.entries().get(player).map_or(100, |e| {
            let v = e.report.volume.min(100);
            if e.report.ducked { (f32::from(v) * DUCKED) as u8 } else { v }
        })
    }
}

/// A player's sync play secret: 16 random bytes, as hex.
fn new_secret() -> String {
    cratarr_core::random::random_hex(16)
}

/// Equal, in a time that does not tell how much of it is.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// A ducked player plays at this part of its volume (as the app ducks: PlayOnLink's DUCKED).
const DUCKED: f32 = 0.25;

/// The commands for one connected player; dropping it (the connection closed) marks the player offline.
pub struct Commands {
    pub rx: mpsc::Receiver<String>,
    play_on: Arc<PlayOn>,
    name: String,
    id: u64,
}

impl tokio_stream::Stream for Commands {
    type Item = String;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<String>> {
        self.rx.poll_recv(cx)
    }
}

impl Drop for Commands {
    fn drop(&mut self) {
        self.play_on.disconnected(&self.name, self.id);
    }
}

/// A command's name as players are told it (`play`, `stop`…), for the log.
fn command_name(c: &Command) -> String {
    serde_json::to_value(c).ok().and_then(|v| v["command"].as_str().map(str::to_string)).unwrap_or_default()
}

/// A track as its source knows it, to tell whether two are the same track.
fn key(t: Option<&QueueTrack>) -> Option<(String, String)> {
    t.map(|t| (t.source.clone(), t.id.clone()))
}

fn valid_name(name: &str) -> Result<(), ToggleError> {
    if name.trim().is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err(ToggleError::BadSettings("a player's name is 1 to 64 characters, no control characters".into()));
    }
    Ok(())
}

/// Tracks given (or an album's), picked by the rules every play follows (cratarr-rules): at most `most` (at most 500),
/// in order from the one at `start`, or a shuffle of them; the one that plays first with them. Their own order is kept
/// on them first (`n`).
fn picked_from(tracks: Vec<QueueTrack>, how: How, start: Option<super::play::Start>, most: usize) -> (Vec<QueueTrack>, usize) {
    let tracks = numbered(tracks);
    let at = match start {
        Some(super::play::Start::Place(p)) => Some(p),
        _ => None,
    };
    let p = cratarr_rules::pick(tracks.len(), how, at, most.clamp(1, QUEUE_MOST), &mut super::play::rng());
    (cratarr_rules::take(&tracks, &p.chosen), p.index)
}

/// The album's or playlist's own order kept on its tracks, where they came without (Repeat all's rounds follow it).
fn numbered(mut tracks: Vec<QueueTrack>) -> Vec<QueueTrack> {
    for (i, t) in tracks.iter_mut().enumerate().filter(|(_, t)| t.lane.is_none() && t.n.is_none()) {
        t.n = u32::try_from(i).ok();
    }
    tracks
}

/// A Bandcamp album's tracks that can be heard, as players hold them (SPLIT-PLAN P8: up here, with `QueueTrack`).
pub trait QueueTracks {
    fn queue_tracks(&self) -> Vec<QueueTrack>;
}

impl QueueTracks for cratarr_outside::bandcamp::Album {
    /// Its tracks that can be heard, as players hold them (`QueueTrack`): each with its own name, artist, album and
    /// length from the page, its album's id `track_id(page, 0)`.
    fn queue_tracks(&self) -> Vec<QueueTrack> {
        let album_id = cratarr_outside::bandcamp::track_id(&self.url, 0);
        self.tracks
            .iter()
            .filter(|t| t.plays())
            .map(|t| QueueTrack {
                source: cratarr_outside::bandcamp_ids::SOURCE.into(),
                id: cratarr_outside::bandcamp::track_id(&self.url, t.n),
                name: t.title.clone(),
                artist: Some(t.artist.clone().unwrap_or_else(|| self.artist.clone())),
                album: Some(self.title.clone()),
                album_id: Some(album_id.clone()),
                duration_secs: t.duration_secs,
                n: Some(t.n),
                ..Default::default()
            })
            .collect()
    }
}

/// An album of Cratarr's own library (decision 0032) for `play` and `add`, in its order, or a Bandcamp album by its id
/// (`track_id(page, 0)`, decision 0071) as its previews. `None` when none is asked for.
async fn own_album(library: Option<Arc<cratarr_index::serve::library::Library>>, catalogue: Option<Arc<cratarr_store::catalogue::Catalogue>>, from: &PlayFrom, by: cratarr_outside::app::outside::By) -> Result<Option<Vec<QueueTrack>>, ToggleError> {
    let Some(album) = from.album.clone() else { return Ok(None) };
    if cratarr_outside::bandcamp_ids::is_preview(&album) {
        let (page, _) = cratarr_outside::bandcamp_ids::read_id(&album).ok_or_else(|| ToggleError::Refused("That is not an album on Bandcamp.".into()))?;
        let a = cratarr_outside::bandcamp::Bandcamp::get().album(&page, by).await.map_err(|e| ToggleError::Refused(format!("{e:#}")))?;
        return Ok(Some(a.queue_tracks()));
    }
    let Some((library, catalogue)) = library.zip(catalogue) else { return Err(ToggleError::Refused("Cratarr's own library is not open.".into())) };
    let library2 = library.clone();
    let songs = cratarr_core::run::spawn_blocking(move || -> Result<Vec<cratarr_index::serve::api::Song>> {
        Ok(library2.album(&album)?.and_then(|a| a.song).unwrap_or_default())
    })
    .await
    .map_err(|e| anyhow::anyhow!("{e}"))??;
    Ok(Some(songs.into_iter().map(|s| super::play::own_track(Some(&library), Some(&catalogue), s)).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
            use cratarr_base::{app::playon_base::AnnounceState, app::playon_base::Announcing, app::playon_base::Command, app::playon_base::Landing, app::playon_base::MovedTo, app::playon_base::PlayFrom, app::playon_base::QueueTrack, app::playon_base::Sleep, app::playon_base::TrackIds};

    /// The audit of 0.18.8 (L1): a failing Play On webhook was logged with its whole address, webhook id and all, and kept in
    /// diagnostics. A log line names the host only, and reqwest's error goes without its address.
    #[test]
    fn a_webhook_is_logged_without_its_id() {
        assert_eq!(hook_shown("http://homeassistant.local:8123/api/webhook/cratarr_players_abc123"), "http://homeassistant.local:8123");
        assert_eq!(hook_shown("https://ha.example.org/api/webhook/abc?x=1"), "https://ha.example.org");
        assert_eq!(hook_shown("not an address"), "a webhook (no valid address)");
        let src = cratarr_test_utils::code::production(include_str!("playon.rs"));
        let (whole, bare) = (concat!("webhook {", "url}"), concat!("e.without", "_url()"));
        assert!(!src.contains(whole), "a log line names a webhook by its whole address");
        assert!(src.contains(bare), "reqwest's error carries the address: logged without_url()");
    }

    /// A saved queue of one track in `lane`, as `queues.json` holds it: any word, so one no player writes can be written.
    fn saved_with_lane(lane: &str) -> serde_json::Value {
        let track = QueueTrack { id: "tr-1".into(), source: "cratarr".into(), ..Default::default() };
        let mut v = serde_json::to_value(Saved { queue: Queue { tracks: vec![track], ..Default::default() }, ..Default::default() }).unwrap();
        v["tracks"][0]["lane"] = lane.into();
        v
    }

    /// Saved queues that did not all read are kept aside as they were before the first save writes only what came back:
    /// one copy, the latest, replaced each time; none where everything read.
    #[test]
    fn saved_queues_that_did_not_all_read_are_kept_aside() {
        let d = std::env::temp_dir().join(format!("cratarr-queues-unread-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        let (file, aside) = (d.join("queues.json"), d.join("queues.unread.json"));
        let one_left_out = serde_json::json!({ "player-a": saved_with_lane("elsewhere"), "player-b": saved_with_lane("autoplay") }).to_string();
        std::fs::write(&file, &one_left_out).unwrap();
        assert_eq!(read_saved_queues(&file).keys().map(String::as_str).collect::<Vec<_>>(), ["player-b"]);
        assert_eq!(std::fs::read_to_string(&aside).ok().as_deref(), Some(one_left_out.as_str()), "kept aside as it was");
        std::fs::write(&file, "[1, 2]").unwrap();
        assert!(read_saved_queues(&file).is_empty());
        assert_eq!(std::fs::read_to_string(&aside).ok().as_deref(), Some("[1, 2]"), "one copy, the latest");
        std::fs::remove_file(&aside).unwrap();
        std::fs::write(&file, serde_json::json!({ "player-b": saved_with_lane("autoplay") }).to_string()).unwrap();
        assert_eq!(read_saved_queues(&file).len(), 1);
        assert!(!aside.exists(), "nothing left out: nothing kept aside");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "no copies besides");
        std::fs::remove_dir_all(&d).ok();
    }

    /// One saved queue that will not read (here a lane no player writes) is left out for its player alone, named; another
    /// player's comes back. A file that is no map of players is an error, not an empty start.
    #[test]
    fn a_saved_queue_that_will_not_read_is_left_out_alone() {
        let text = serde_json::json!({ "player-a": saved_with_lane("elsewhere"), "player-b": saved_with_lane("autoplay") }).to_string();
        let (saved, unread) = saved_queues(&text).unwrap();
        assert_eq!(saved.keys().map(String::as_str).collect::<Vec<_>>(), ["player-b"], "the other player's queue comes back");
        assert_eq!(unread.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(), ["player-a"], "the one left out is named");
        assert!(saved_queues("[1, 2]").is_err(), "no map of players");
    }

    #[test]
    fn a_webhook_failure_is_logged_with_its_causes() {
        #[derive(Debug, thiserror::Error)]
        #[error("error sending request for url")]
        struct Sending(#[source] std::io::Error);
        let refused = Sending(std::io::Error::new(std::io::ErrorKind::ConnectionRefused, "connection refused"));
        assert_eq!(causes(&refused), "error sending request for url: connection refused");
        assert_eq!(causes(&std::io::Error::other("plain")), "plain");
    }

    #[test]
    fn commands_read_as_home_assistant_sends_them_and_reach_the_player_resolved() {
        let c: Command = serde_json::from_str(r#"{"command":"play","playlist":"Chill","shuffle":true}"#).unwrap();
        let chill = PlayFrom { playlist: Some("Chill".into()), ..PlayFrom::default() };
        assert_eq!(c, Command::Play { from: chill, tracks: None, index: 0, position_ms: 0, shuffle: true, paused: false, queue_id: None, queue_name: None });
        let c: Command = serde_json::from_str(r#"{"command":"play","library":true,"shuffle":true,"limit":50}"#).unwrap();
        let library = PlayFrom { library: true, limit: Some(50), ..PlayFrom::default() };
        assert_eq!(c, Command::Play { from: library, tracks: None, index: 0, position_ms: 0, shuffle: true, paused: false, queue_id: None, queue_name: None });
        let c: Command = serde_json::from_str(r#"{"command":"play","album":"al-x"}"#).unwrap();
        assert!(matches!(c, Command::Play { from: PlayFrom { album: Some(a), favourites: false, .. }, .. } if a == "al-x"));
        let c: Command = serde_json::from_str(r#"{"command":"seek","percent":50}"#).unwrap();
        assert_eq!(c, Command::Seek { position_ms: None, percent: Some(50.0), by_ms: None, wind: false });
        assert_eq!(serde_json::from_str::<Command>(r#"{"command":"duck"}"#).unwrap(), Command::Duck);
        // The announce channel (0.9): a clip by url, its id the caller's or none (Cratarr gives one).
        assert_eq!(
            serde_json::from_str::<Command>(r#"{"command":"announce","url":"http://ha:8123/api/tts_proxy/a.mp3","id":"ha-1"}"#).unwrap(),
            Command::Announce { url: "http://ha:8123/api/tts_proxy/a.mp3".into(), id: "ha-1".into() }
        );
        assert_eq!(serde_json::from_str::<Command>(r#"{"command":"announce","url":"u"}"#).unwrap(), Command::Announce { url: "u".into(), id: String::new() });
        let r: Report = serde_json::from_str(r#"{"index":0,"position_ms":0,"playing":true,"announce":{"id":"ha-1","state":"done"}}"#).unwrap();
        assert_eq!(r.announce, Some(Announcing { id: "ha-1".into(), state: AnnounceState::Done, error: None, timeline: None }));
        // With its timeline (0.9.1): each part as far as it came, and the duck's exit after the speech.
        let r: Report = serde_json::from_str(
            r#"{"index":0,"position_ms":0,"playing":true,"announce":{"id":"ha-2","state":"done","timeline":{"clip_ms":2400,"started_ms":120,"ducked_ms":150,"speech_end_ms":2380,"released_ms":3100,"done_ms":3350}}}"#,
        )
        .unwrap();
        let a = r.announce.unwrap();
        let t = a.timeline.clone().unwrap();
        assert_eq!((t.clip_ms, t.done_ms, t.gave_up), (Some(2400), Some(3350), false));
        assert_eq!(t.release_after_speech_ms(), Some(720));
        assert_eq!(
            a.summary(),
            "announcement ha-2 done: clip 2400 ms, started 120 ms, ducked 150 ms, speech ended 2380 ms, released 3100 ms, done 3350 ms; the music back up 720 ms after the speech"
        );
        let gave_up: Announcing = serde_json::from_str(r#"{"id":"ha-3","state":"failed","error":"the music stopped under it","timeline":{"clip_ms":2000,"gave_up":true}}"#).unwrap();
        assert_eq!(gave_up.summary(), "announcement ha-3 failed (the music stopped under it): clip 2000 ms; given up");
        // To the player: tracks, never the playlist's name or the shuffle wish.
        let to_player = Command::play(vec![], 2, 5);
        assert_eq!(serde_json::to_string(&to_player).unwrap(), r#"{"command":"play","tracks":[],"index":2,"position_ms":5}"#);
        assert_eq!(serde_json::to_string(&Command::Seek { position_ms: Some(9), percent: None, by_ms: None, wind: false }).unwrap(), r#"{"command":"seek","position_ms":9}"#);
        // The sleep timer: a time, the end of the track, or null to clear it; passed on as it came.
        let c: Command = serde_json::from_str(r#"{"command":"sleep","at_ms":1760000000000}"#).unwrap();
        assert_eq!(c, Command::Sleep { at_ms: Some(1_760_000_000_000), end_of_track: false });
        assert_eq!(serde_json::to_string(&c).unwrap(), r#"{"command":"sleep","at_ms":1760000000000}"#);
        let c: Command = serde_json::from_str(r#"{"command":"sleep","at_ms":null,"end_of_track":true}"#).unwrap();
        assert_eq!(serde_json::to_string(&c).unwrap(), r#"{"command":"sleep","at_ms":null,"end_of_track":true}"#);
        let mut q = Queue::default();
        assert_eq!(q.edit(Command::Sleep { at_ms: None, end_of_track: false }).unwrap(), Command::Sleep { at_ms: None, end_of_track: false });
        assert_eq!(q.version, 0);
    }

    #[test]
    fn a_sleep_timer_shows_while_the_player_keeps_one() {
        let mut e = Entry::new();
        assert_eq!(e.view("p", false).sleep, None);
        e.report.sleep = Some(Sleep { at_ms: Some(5), end_of_track: false });
        assert_eq!(e.view("p", false).sleep, Some(Sleep { at_ms: Some(5), end_of_track: false }));
        // One that fired, reported empty, is no timer.
        e.report.sleep = Some(Sleep::default());
        assert_eq!(e.view("p", false).sleep, None);
    }

    #[test]
    fn a_player_its_device_holds_back_says_why() {
        let mut e = Entry::new();
        assert_eq!(e.view("p", false).held, None);
        // As the app reports it (decision 0031, amended 2026-10-19); an app from before it says nothing.
        let r: Report = serde_json::from_str(r#"{"index":0,"position_ms":0,"playing":false,"held":"Android would not let it play"}"#).unwrap();
        e.report = r;
        assert_eq!(e.view("p", false).held.as_deref(), Some("Android would not let it play"));
        e.report = serde_json::from_str(r#"{"index":0,"position_ms":0,"playing":true,"held":null}"#).unwrap();
        assert_eq!(e.view("p", false).held, None);
    }

    /// A player online: connected (its commands go nowhere) and just heard from.
    fn online_entry() -> Entry {
        let mut e = Entry::new();
        let (tx, _) = mpsc::channel(1);
        e.connection = Some((1, tx));
        e
    }

    #[test]
    fn a_players_notice_reaches_the_page_steering_it() {
        // SCENARIOS-RD1 RD1.4: the app's notice of an empty Radio answer, passed on in its view as it says it.
        let mut e = online_entry();
        e.report = serde_json::from_str(r#"{"index":0,"position_ms":0,"playing":true,"notice":{"what":"radio","why":"none_here","track":"a"}}"#).unwrap();
        let v = serde_json::to_value(e.view("p", false)).unwrap();
        assert_eq!(v["notice"], serde_json::json!({"what": "radio", "why": "none_here", "track": "a"}), "{v}");
        // A report without one lets it go.
        e.report = serde_json::from_str(r#"{"index":0,"position_ms":0,"playing":true}"#).unwrap();
        assert!(serde_json::to_value(e.view("p", false)).unwrap().get("notice").is_none());
        // One not read as a notice is none, and the report is still taken.
        let r: Report = serde_json::from_str(r#"{"index":0,"position_ms":7,"playing":true,"notice":{"what":1}}"#).unwrap();
        assert_eq!((r.notice, r.position_ms), (None, 7));
    }

    #[test]
    fn a_driven_players_speed_and_landing_reach_the_page_driving_it() {
        // As a page reports while it holds (0.11.1, lib/playOnTarget): its speed as measured, and where the hold lands.
        let mut e = online_entry();
        e.report = serde_json::from_str(r#"{"index":0,"position_ms":30000,"duration_ms":200000,"playing":true,"speed_x":4,"landing":{"index":1,"position_ms":5000,"top_x":16}}"#).unwrap();
        let v = serde_json::to_value(e.view("p", false)).unwrap();
        assert_eq!((v["speed_x"].as_f64(), v.get("accel_x")), (Some(4.0), None));
        assert_eq!(v["landing"], serde_json::json!({"index": 1, "position_ms": 5000, "top_x": 16.0}));
        // Its hold over: null, so the page driving it lets its hold go; at its music's own speed a page says none.
        e.report = serde_json::from_str(r#"{"index":1,"position_ms":5000,"playing":true,"landing":null}"#).unwrap();
        let v = serde_json::to_value(e.view("p", false)).unwrap();
        assert_eq!(v.get("landing"), Some(&serde_json::Value::Null));
        assert!(v.get("speed_x").is_none());
        // A landing not read as one is none; the report is still taken.
        let r: Report = serde_json::from_str(r#"{"index":0,"position_ms":0,"playing":true,"landing":{"index":"x"}}"#).unwrap();
        assert_eq!(r.landing, Some(None));
        // A player from before says none of them: its view leaves them out, as before.
        e.report = serde_json::from_str(r#"{"index":0,"position_ms":0,"playing":true}"#).unwrap();
        let v = serde_json::to_value(e.view("p", false)).unwrap();
        assert!(["speed_x", "accel_x", "landing"].iter().all(|k| v.get(k).is_none()), "{v}");
        // The app's deck (0075), as it reports it: passed on (the audit, 2026-10-29: it was dropped here).
        e.report = serde_json::from_str(r#"{"index":0,"position_ms":0,"playing":true,"speed_x":1.0,"accel_x":0.0}"#).unwrap();
        let v = e.view("p", false);
        assert_eq!((v.speed_x, v.accel_x, v.landing), (Some(1.0), Some(0.0), None));
    }

    #[test]
    fn a_winding_player_is_counted_on_at_its_speed_between_its_reports() {
        let ago = |ms: u64| Instant::now().checked_sub(Duration::from_millis(ms)).unwrap();
        let mut e = online_entry();
        // A page winding back at 8× (0.11.1): a second after its report, 8 s further back.
        e.report = serde_json::from_str(r#"{"index":0,"position_ms":60000,"duration_ms":200000,"playing":true,"rewinding":true,"speed_x":-8}"#).unwrap();
        e.at = ago(1_000);
        let p = e.position_now();
        assert!((50_400..=52_000).contains(&p), "{p}");
        assert!(e.view("p", false).position_ms.abs_diff(p) < 400, "the view's place is the one counted on");
        // Silent longer than a wind reports: counted on no further than WIND_COUNTED, and never before the start.
        e.at = ago(10_000);
        assert_eq!(e.position_now(), 60_000 - 8 * 2_000);
        e.report.position_ms = 5_000;
        assert_eq!(e.position_now(), 0);
        // Forwards at 30×: never past the track's end.
        e.report = serde_json::from_str(r#"{"index":0,"position_ms":190000,"duration_ms":200000,"playing":true,"rewinding":true,"speed_x":30}"#).unwrap();
        assert_eq!(e.position_now(), 200_000);
        // A page's hold at 4× (not the tape's wind: `rewinding` false): at its speed too.
        e.report = Report { index: 0, position_ms: 30_000, duration_ms: Some(200_000), playing: true, speed_x: Some(4.0), ..Report::default() };
        e.at = ago(500);
        let p = e.position_now();
        assert!((32_000..=32_800).contains(&p), "{p}");
        // Its music's own speed (a group's drift with it) and still: counted on at 1× while it plays, as before.
        for speed in [1.0, 1.0004, 0.0] {
            e.report = Report { index: 0, position_ms: 30_000, duration_ms: Some(200_000), playing: true, speed_x: Some(speed), ..Report::default() };
            e.at = ago(10_000);
            let p = e.position_now();
            assert!((40_000..=40_800).contains(&p), "{speed}: {p}");
        }
        // A wind from a player that says no speed: where it said, as before; paused, a speed is not counted on; nor
        // once it is offline.
        e.report = Report { index: 0, position_ms: 30_000, playing: true, rewinding: true, ..Report::default() };
        assert_eq!(e.position_now(), 30_000);
        e.report = Report { index: 0, position_ms: 30_000, playing: false, speed_x: Some(4.0), ..Report::default() };
        assert_eq!(e.position_now(), 30_000);
        e.report = Report { index: 0, position_ms: 30_000, playing: true, rewinding: true, speed_x: Some(-8.0), ..Report::default() };
        e.connection = None;
        assert_eq!(e.position_now(), 30_000);
    }

    #[test]
    fn a_winds_speed_and_landing_are_news_and_a_groups_drift_is_not() {
        let mut e = online_entry();
        e.report = Report { index: 0, playing: true, speed_x: Some(1.0), accel_x: Some(0.0), ..Report::default() };
        let one = still(&e.view("p", false));
        (e.report.speed_x, e.report.accel_x) = (Some(1.0004), Some(0.3));
        assert_eq!(still(&e.view("p", false)), one, "a group's drift, and how fast a speed changes, are no news");
        e.report.speed_x = Some(4.0);
        let four = still(&e.view("p", false));
        assert_ne!(four, one);
        e.report.landing = Some(Some(Landing { index: 0, position_ms: 9_000, top_x: None }));
        assert_ne!(still(&e.view("p", false)), four);
    }

    #[test]
    fn a_track_shows_its_own_ids_only() {
        let t = |id: &str| QueueTrack { source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() };
        let mut e = Entry::new();
        e.queue.edit(Command::play(vec![t("tr-1"), t("tr-2")], 0, 0)).unwrap();
        e.report.index = 0;
        let ids = TrackIds { track_id: Some("tr-1".into()), album_id: Some("al-one".into()), album_artist: None };
        e.ids = (key(e.queue.tracks.first()), ids.clone());
        assert_eq!(e.view("p", false).ids, ids);
        // Another queue played: Cratarr's copy changes before the player reports, at the same place.
        e.queue.edit(Command::play(vec![t("tr-9")], 0, 0)).unwrap();
        let v = e.view("p", false);
        assert_eq!(v.track.map(|t| t.id).as_deref(), Some("tr-9"));
        assert_eq!(v.ids, TrackIds::default(), "never the last album's ids beside this track");
        assert_ne!(key(e.queue.tracks.first()), e.ids.0, "a new track to look up when the player reports");
    }

    /// X6: two playlists alike but for their capitals (one's own and another's shared) need the exact name; of two of one name, the
    /// asker's own.
    #[test]
    fn two_playlists_differing_only_in_capitals_need_the_exact_name() {
        let pl = |id: &str, name: &str, mine: bool| (id.to_string(), name.to_string(), mine);
        let list = [pl("pl-1", "Chill", true), pl("pl-2", "CHILL", false), pl("pl-3", "Road", false)];
        assert_eq!(named_in(&list, "chill"), None, "two alike: the exact name is needed");
        assert_eq!(named_in(&list, "CHILL").as_deref(), Some("pl-2"));
        assert_eq!(named_in(&list, "Chill").as_deref(), Some("pl-1"));
        assert_eq!(named_in(&list, "road").as_deref(), Some("pl-3"), "one alone: whatever its capitals");
        assert_eq!(named_in(&list, "pl-3").as_deref(), Some("pl-3"), "an id as it is");
        assert_eq!(named_in(&[pl("pl-4", "Road", false), pl("pl-5", "Road", true)], "Road").as_deref(), Some("pl-5"), "of one name, the asker's own");
    }

    /// Y12 (X6): two shared playlists of one exact name, neither the asker's own, are no such playlist, not the first in the list; one
    /// of the asker's own of that name is still meant first, and another's alone of it is meant.
    #[test]
    fn two_shared_playlists_of_one_name_are_no_such_playlist() {
        let pl = |id: &str, name: &str, mine: bool| (id.to_string(), name.to_string(), mine);
        let theirs = [pl("pl-1", "Chill", false), pl("pl-2", "Chill", false)];
        assert_eq!(named_in(&theirs, "Chill"), None, "two alike: neither is meant");
        assert_eq!(named_in(&theirs, "chill"), None);
        let with_mine = [pl("pl-1", "Chill", false), pl("pl-2", "Chill", false), pl("pl-3", "Chill", true)];
        assert_eq!(named_in(&with_mine, "Chill").as_deref(), Some("pl-3"), "the asker's own first");
        assert_eq!(named_in(&[pl("pl-1", "Chill", false), pl("pl-2", "CHILL", false)], "Chill").as_deref(), Some("pl-1"), "one alone of that very name");
    }

    #[test]
    fn tracks_given_are_picked_as_any_play() {
        let t = |i: usize| QueueTrack { source: "cratarr".into(), id: format!("tr-{i}"), ..QueueTrack::default() };
        let given: Vec<QueueTrack> = (0..600).map(t).collect();
        // In order from the 551st: it and the 49 after it, it first to play, none before it (the history holds only what
        // played: decision 0033, amended); each keeps its place in what was given.
        let (tracks, index) = picked_from(given.clone(), How::Play, Some(super::super::play::Start::Place(550)), QUEUE_MOST);
        assert_eq!((tracks.len(), index, tracks[index].id.as_str()), (50, 0, "tr-550"));
        assert_eq!(tracks.iter().map(|t| t.n).collect::<Vec<_>>(), (550..600u32).map(Some).collect::<Vec<_>>());
        // A shuffle draws from all of them; a limit asked caps it.
        let (tracks, index) = picked_from(given.clone(), How::Shuffle, None, 50);
        assert_eq!((tracks.len(), index), (50, 0));
        assert!(tracks.iter().any(|t| t.n > Some(500)), "drawn from all 600 (one chance in 10^10 of none past 500)");
        // A small play from its third track: that track alone.
        let (tracks, index) = picked_from(given[..3].to_vec(), How::Play, Some(super::super::play::Start::Place(2)), QUEUE_MOST);
        assert_eq!((tracks.len(), index), (1, 0));
    }

    #[test]
    fn kept_queues_are_saved_with_the_queue() {
        let s: Saved = serde_json::from_str(
            r#"{"version":3,"tracks":[],"kept":[{"version":1,"tracks":[{"source":"cratarr","id":"tr-1","name":"One"}],"id":"q1","name":"Morning","renamed":true,"entry":"e1","position_ms":5,"playing":true,"updated":9}]}"#,
        )
        .unwrap();
        assert_eq!((s.kept[0].queue.name.as_str(), s.kept[0].queue.renamed, s.kept[0].position_ms), ("Morning", true, 5));
        let again: Saved = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(again.kept, s.kept);
    }

    #[test]
    fn names_that_cannot_be_a_player() {
        assert!(valid_name("Salon tablet").is_ok());
        assert!(valid_name(" ").is_err());
        assert!(valid_name("a\nb").is_err());
        assert!(valid_name(&"x".repeat(65)).is_err());
    }

    #[test]
    fn a_new_queue_arms_autoplay_as_the_account_says() {
        use cratarr_domain::app::radio_base::AutoMode;
        assert_eq!(armed(&serde_json::json!({})), Some((AutoMode::Similar, false)), "nothing said: armed, the default mode");
        assert_eq!(armed(&serde_json::json!({ "autoplay": { "mode": "era", "albums": true } })), Some((AutoMode::Era, true)));
        assert_eq!(armed(&serde_json::json!({ "autoplay": { "mode": "artist", "arm": false } })), None);
        assert_eq!(armed(&serde_json::json!({ "autoplay": null })), None, "an old Autoplay off");
        assert_eq!(armed(&serde_json::json!({ "autoplay": { "mode": "nonsense" } })), Some((AutoMode::Similar, false)));
    }

    /// TYPED-CONTRACT-T1 rank 1 (D1): the report's generated type says what serde takes, a null too, where the page sends
    /// one (its sleep timer cleared, its Autoplay inside nothing).
    #[test]
    fn the_reports_type_takes_the_nulls_it_is_sent() {
        let report: Report = serde_json::from_str(r#"{"index":0,"position_ms":0,"playing":true,"sleep":null,"autoplay":{"within":null}}"#).unwrap();
        assert_eq!((report.sleep, report.autoplay.flatten().map(|a| a.within)), (None, Some(None)), "serde takes both");
        let out = std::env::temp_dir().join(format!("cratarr-t1-report-{}", std::process::id()));
        <Report as ts_rs::TS>::export_all(&ts_rs::Config::from_env().with_out_dir(&out)).unwrap();
        let written = |name: &str| std::fs::read_to_string(out.join(format!("{name}.ts"))).unwrap();
        let (report, autoplay) = (written("PlayerReport"), written("Autoplay"));
        std::fs::remove_dir_all(&out).ok();
        assert!(report.contains("sleep?: Sleep | null,"), "{report}");
        assert!(autoplay.contains("within?: Within | null,"), "{autoplay}");
    }

    #[test]
    fn a_stop_names_where_the_music_went_only_at_a_handover() {
        // From before (pages, Home Assistant, the app): a plain stop still reads, and is sent as it was.
        let plain: Command = serde_json::from_str(r#"{"command":"stop"}"#).unwrap();
        assert_eq!(plain, Command::Stop { moved_to: None, kept: false });
        assert_eq!(serde_json::to_string(&plain).unwrap(), r#"{"command":"stop"}"#);
        let moved = Command::Stop { moved_to: Some("tablet".into()), kept: false };
        assert_eq!(serde_json::to_string(&moved).unwrap(), r#"{"command":"stop","moved_to":"tablet"}"#);
        assert_eq!(serde_json::from_str::<Command>(r#"{"command":"stop","moved_to":"tablet"}"#).unwrap(), moved);
    }

    #[test]
    fn where_the_music_went_is_shown_only_to_one_who_may_reach_it() {
        let mut entries = HashMap::new();
        for (name, shared) in [("Kitchen", true), ("Salon", true), ("Ann phone", false)] {
            let mut e = Entry::new();
            (e.owner, e.shared) = (Some("ann".into()), shared);
            entries.insert(name.to_string(), e);
        }
        let shown = |entries: &HashMap<String, Entry>, user: &str, away: bool| {
            let e = &entries["Kitchen"];
            whose_view(e.view("Kitchen", false), entries, e, Some(user), None, away).moved_to.map(|m| m.player)
        };
        let moved = |entries: &mut HashMap<String, Entry>, to: &str| {
            entries.get_mut("Kitchen").unwrap().moved_to = Some((MovedTo { player: to.into(), at: 1 }, Instant::now()));
        };
        moved(&mut entries, "Ann phone");
        assert_eq!(shown(&entries, "ann", true).as_deref(), Some("Ann phone"), "one's own, from anywhere");
        assert_eq!(shown(&entries, "bob", false), None, "another's own device: not theirs to reach");
        moved(&mut entries, "Salon");
        assert_eq!(shown(&entries, "bob", false).as_deref(), Some("Salon"), "another's shared device, at home");
        assert_eq!(shown(&entries, "bob", true), None, "away");
    }
}
