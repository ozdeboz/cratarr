//! What each user did with the music (decision 0030): plays, last played, ratings, stars, the saved play queue, and
//! when an album was first added where that is known better than the catalogue does (imported from a media server).
//! Its own SQLite file, never derived from anything: it belongs in backups. Nothing here is removed when a file goes
//! missing; a song comes back to its data by its id, or by its persistent id once the catalogue renumbered its tracks.
//! An import from a media server also keeps what it last brought in per item (`imported`), so the next one adds only
//! what changed on the server since (`serve::import`).
//!
//! The annotation table is Navidrome's (`db/migrations`, `persistence/sql_annotations.go`,
//! https://github.com/navidrome/navidrome, GPL-3.0-or-later, Copyright the Navidrome authors), translated: one row per
//! user and item with plays, last played, rating and star, unique on (user, item, kind). Changed: songs also keep
//! their persistent id; the play queue holds song ids as text. Bookmarks (a position kept in a song) are Navidrome's
//! too (`persistence/sql_bookmarks.go`), one per user and song; changed: they follow the song by its persistent id, as
//! its annotation does.

pub mod albums;
pub mod labels;
pub mod moved;
pub mod offline;
pub mod overrides;
pub mod playlists;
pub mod preferences;
pub mod scrobbles;
pub mod tags;
pub mod words;
pub mod works;

use cratarr_core::db::file::UserdataTx;
use cratarr_domain::ids::AccountId;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};
use cratarr_core::db::step::Step;

// journal_size_limit: as the catalogue's (the log's file cut back after a checkpoint).
pub const SCHEMA: &str = "
PRAGMA journal_mode = WAL;
-- What the user data remembers of elsewhere (0101): which catalogue its track ids are of, and the highest id given out.
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
PRAGMA journal_size_limit = 8388608;
PRAGMA synchronous = NORMAL;
CREATE TABLE IF NOT EXISTS annotation (
  user TEXT NOT NULL, item TEXT NOT NULL, kind TEXT NOT NULL, pid TEXT,
  play_count INTEGER NOT NULL DEFAULT 0, play_date INTEGER, rating INTEGER NOT NULL DEFAULT 0,
  starred INTEGER NOT NULL DEFAULT 0, starred_at INTEGER,
  PRIMARY KEY (user, item, kind)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS annotation_starred ON annotation (user, kind, starred, starred_at);
CREATE INDEX IF NOT EXISTS annotation_played ON annotation (user, kind, play_date);
CREATE INDEX IF NOT EXISTS annotation_plays ON annotation (user, kind, play_count);
CREATE INDEX IF NOT EXISTS annotation_pid ON annotation (pid);
CREATE TABLE IF NOT EXISTS play_queue (
  user TEXT PRIMARY KEY, songs TEXT NOT NULL, current TEXT, position_ms INTEGER NOT NULL DEFAULT 0,
  changed INTEGER NOT NULL, changed_by TEXT);
CREATE TABLE IF NOT EXISTS app_queue (
  user TEXT NOT NULL, client TEXT NOT NULL, songs TEXT NOT NULL, current INTEGER, position_ms INTEGER NOT NULL DEFAULT 0,
  changed INTEGER NOT NULL, PRIMARY KEY (user, client)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS added (album TEXT PRIMARY KEY, at INTEGER NOT NULL, origin TEXT NOT NULL);
-- The 0.16 first start's migration report (decision 0101's one-way migration), one row per part (`playlists`, `records`,
-- `libraries`): when it ran (epoch s), and what it found as JSON (`put_migration_part`).
CREATE TABLE IF NOT EXISTS migration_report (part TEXT PRIMARY KEY, at INTEGER NOT NULL, report TEXT NOT NULL) WITHOUT ROWID;
-- What was said of a copy that waited in Incoming: `folder` is its catalogue folder, -1 from before records had copies.
CREATE TABLE IF NOT EXISTS album_review (album TEXT NOT NULL, folder INTEGER NOT NULL DEFAULT -1, base TEXT NOT NULL, state TEXT NOT NULL, at INTEGER NOT NULL, undo TEXT,
  name TEXT NOT NULL, album_artist TEXT NOT NULL, PRIMARY KEY (album, folder));
CREATE INDEX IF NOT EXISTS album_review_by_base ON album_review (base);
CREATE TABLE IF NOT EXISTS imported (
  account TEXT NOT NULL, source TEXT NOT NULL, server_user TEXT NOT NULL, kind TEXT NOT NULL, item TEXT NOT NULL,
  server_item TEXT, pid TEXT, plays INTEGER NOT NULL DEFAULT 0, played INTEGER, starred INTEGER NOT NULL DEFAULT 0,
  rating INTEGER NOT NULL DEFAULT 0, at INTEGER NOT NULL,
  PRIMARY KEY (account, source, server_user, kind, item)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS imported_pid ON imported (pid);
CREATE TABLE IF NOT EXISTS import_choices (source TEXT PRIMARY KEY, choice TEXT NOT NULL);
-- A background read or matching its source refused (asked Cratarr to wait, out of reach, switched off), by its key: when last, how
-- many times in a row (SCENARIOS-S2.3: it waits before it is due again). An answer clears it.
CREATE TABLE IF NOT EXISTS refusals (key TEXT PRIMARY KEY, at INTEGER NOT NULL, times INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS bookmark (
  user TEXT NOT NULL, item TEXT NOT NULL, pid TEXT, position_ms INTEGER NOT NULL, comment TEXT NOT NULL DEFAULT '',
  created INTEGER NOT NULL, changed INTEGER NOT NULL, changed_by TEXT,
  PRIMARY KEY (user, item)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS bookmark_pid ON bookmark (pid);
CREATE TABLE IF NOT EXISTS visual_snapshot (
  user TEXT NOT NULL, id TEXT NOT NULL, name TEXT NOT NULL, settings TEXT NOT NULL, created INTEGER NOT NULL, picture TEXT,
  PRIMARY KEY (user, id));
CREATE TABLE IF NOT EXISTS visual_rating (
  user TEXT NOT NULL, at INTEGER NOT NULL, a TEXT NOT NULL, b TEXT NOT NULL, choice TEXT NOT NULL, track TEXT,
  context TEXT);
CREATE TABLE IF NOT EXISTS visual_thumb (user TEXT NOT NULL, at INTEGER NOT NULL, thumb TEXT NOT NULL, body TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS visual_limits (
  user TEXT PRIMARY KEY, version INTEGER NOT NULL, limits TEXT NOT NULL, at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS user_settings (user TEXT PRIMARY KEY, version INTEGER NOT NULL, settings TEXT NOT NULL, at INTEGER NOT NULL);
-- Every track heard (decision 0064): only added to, kept forever. `event`: the player's own id for it, so a report sent
-- again is one row.
CREATE TABLE IF NOT EXISTS plays (
  user TEXT NOT NULL, song TEXT NOT NULL, pid TEXT, at INTEGER NOT NULL, heard_secs REAL, length_secs REAL,
  ended TEXT NOT NULL, counted INTEGER NOT NULL, player TEXT, output TEXT, context TEXT, event TEXT);
CREATE INDEX IF NOT EXISTS plays_by_user ON plays (user, at);
CREATE UNIQUE INDEX IF NOT EXISTS plays_by_event ON plays (event) WHERE event IS NOT NULL;
-- The listening services an account sends its plays to (app::scrobble): the service's user, what it needs to sign in
-- (JSON), and why it stopped (its login refused) until connected again; `off`: switched off in Connections (the owner,
-- 2026-10-24), its sign-in kept and nothing queued meanwhile.
CREATE TABLE IF NOT EXISTS scrobble_target (
  user TEXT NOT NULL, target TEXT NOT NULL, name TEXT NOT NULL, secret TEXT NOT NULL, broken TEXT, at INTEGER NOT NULL,
  PRIMARY KEY (user, target)) WITHOUT ROWID;
-- Plays to send, one per service, oldest first; `next` when to try again, `why` the last failure.
CREATE TABLE IF NOT EXISTS scrobble_queue (
  id INTEGER PRIMARY KEY, user TEXT NOT NULL, target TEXT NOT NULL, song TEXT NOT NULL, at INTEGER NOT NULL,
  tries INTEGER NOT NULL DEFAULT 0, next INTEGER NOT NULL DEFAULT 0, why TEXT);
CREATE INDEX IF NOT EXISTS scrobble_queue_due ON scrobble_queue (next, at);
-- Discover (decision 0069): each account's suggestions as last looked up (JSON, app::discover::Found), and the albums
-- it answered: `no` (Not interested: never again, and an artist twice so is left out), `hidden` (Hide: gone from the
-- list, nothing said of the artist; the owner, 2026-10-24) or `wanted` (asked of Lidarr, before 0.9's requests).
CREATE TABLE IF NOT EXISTS discover_found (user TEXT PRIMARY KEY, at INTEGER NOT NULL, found TEXT NOT NULL) WITHOUT ROWID;
-- Each part of ListenBrainz's picks for an account as it last answered (JSON, discover's app::picks), and its name there then:
-- shown again where a look gets no answer (LOOK-2).
CREATE TABLE IF NOT EXISTS discover_picks (
  user TEXT NOT NULL, part TEXT NOT NULL, name TEXT NOT NULL, at INTEGER NOT NULL, picks TEXT NOT NULL,
  PRIMARY KEY (user, part)) WITHOUT ROWID;
-- Discover's Around artists you play (0.9.7): each account's seeds shown, the group showing and the next (JSON,
-- app::around::State).
CREATE TABLE IF NOT EXISTS discover_around (user TEXT PRIMARY KEY, state TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS discover_answer (
  user TEXT NOT NULL, album TEXT NOT NULL, artist TEXT NOT NULL, answer TEXT NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (user, album)) WITHOUT ROWID;
-- Requests (decision 0070): an album asked for, by whom and when, its own status (pending, approved, declined,
-- cancelled) with who decided and why, and what the fetcher said of it (the rights are the account's, serve::users).
CREATE TABLE IF NOT EXISTS request (
  id INTEGER PRIMARY KEY AUTOINCREMENT, user TEXT NOT NULL, album_key TEXT NOT NULL, artist_key TEXT NOT NULL,
  release_group TEXT, album TEXT NOT NULL, artist TEXT NOT NULL, year INTEGER, cover TEXT,
  at INTEGER NOT NULL, status TEXT NOT NULL, reason TEXT, decided_by TEXT, decided_at INTEGER, fetched TEXT);
CREATE INDEX IF NOT EXISTS request_status ON request (status, at);
-- Discover's discographies (decision 0069 amended, 0.9): an artist's albums and EPs as MusicBrainz lists them (JSON),
-- by the artist's MusicBrainz id, and when they were read; the same for every account.
CREATE TABLE IF NOT EXISTS discography (artist TEXT PRIMARY KEY, at INTEGER NOT NULL, groups TEXT NOT NULL) WITHOUT ROWID;
-- Related artists to explore (0.9.2): an artist's (by MusicBrainz id) as last looked up (JSON), the same for every account.
CREATE TABLE IF NOT EXISTS related_artists (artist TEXT PRIMARY KEY, at INTEGER NOT NULL, found TEXT NOT NULL) WITHOUT ROWID;
-- An album's page on Bandcamp as found when the album was opened (0.9.3; none: not found), by the album's key (its
-- release group, else its artist's and its name's), and when; the same for every account.
CREATE TABLE IF NOT EXISTS bandcamp_found (album TEXT PRIMARY KEY, at INTEGER NOT NULL, page TEXT) WITHOUT ROWID;
-- An album's original year as MusicBrainz gives it (0.9.5): its release's release group's first release year (none:
-- MusicBrainz knew none), by the MusicBrainz release, and when it was asked.
CREATE TABLE IF NOT EXISTS original_years (release TEXT PRIMARY KEY, year INTEGER, at INTEGER NOT NULL) WITHOUT ROWID;
-- An album's release type (0.9.6): its primary type (album, ep, single, other; none: not known there) and its
-- secondary types (joined by U+001F), by `mb:<MusicBrainz release>` (its release group's) or `dc:<album id>` (Discogs'
-- format descriptions), and when it was asked.
CREATE TABLE IF NOT EXISTS release_types (key TEXT PRIMARY KEY, primary_type TEXT, secondary TEXT NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;
-- The albums a renumber look matched to a release (0.9.6): their gaps are tracks the library does not hold, not wrong
-- numbers (Health leaves them out), and when.
CREATE TABLE IF NOT EXISTS renumber_matched (album TEXT PRIMARY KEY, at INTEGER NOT NULL) WITHOUT ROWID;
-- A release group's cover for albums not in the library (0.9.5): the Cover Art Archive's, else Discogs' (none: neither
-- has one), and when it was looked for.
CREATE TABLE IF NOT EXISTS rg_covers (rg TEXT PRIMARY KEY, url TEXT, at INTEGER NOT NULL) WITHOUT ROWID;
-- Discogs' genres and styles for a library album whose files carry none (0.9.5; joined by U+001F, empty: none found),
-- by the album's id, and when they were asked.
CREATE TABLE IF NOT EXISTS discogs_genres (album TEXT PRIMARY KEY, genres TEXT NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;
-- Sleep is no longer kept (the owner, 2026-10-24: not something that should be in Cratarr at all).
DROP TABLE IF EXISTS asleep;
";

/// Until 2026-10-16 the album panel's heart starred the album's id as a song's, where no Subsonic app looked; it is the
/// album's star now. Moves those (the album ids, `al-`) over, keeping the first star's time. Safe to repeat.
const ALBUM_HEARTS: &str = "
INSERT INTO annotation (user, item, kind, starred, starred_at)
  SELECT user, item, 'album', 1, starred_at FROM annotation WHERE kind = 'song' AND item LIKE 'al-%' AND starred = 1
  ON CONFLICT (user, item, kind) DO UPDATE SET starred = 1, starred_at = coalesce(annotation.starred_at, excluded.starred_at);
DELETE FROM annotation WHERE kind = 'song' AND item LIKE 'al-%';
";

/// The week before a user's log began, from the songs' last plays (the owner, 2026-10-23, for 74.3.1: the log began
/// with 74.3, the week before it was only in `annotation`). One row per song last played in the seven days before the
/// user's first row a player told: finished, counted (it was, in `annotation` already: nothing is counted again),
/// context `backfill:annotation`, its own event so running it again adds nothing. Only the last play of each song is
/// known. Run once, as the file opens (`week_before_the_log`).
const WEEK_BEFORE_THE_LOG: &str = "
INSERT INTO plays (user, song, pid, at, heard_secs, length_secs, ended, counted, player, output, context, event)
  SELECT a.user, a.item, a.pid, a.play_date, NULL, NULL, 'finished', 1, NULL, NULL, 'backfill:annotation',
         'backfill:annotation:' || a.user || ':' || a.item || ':' || a.play_date
  FROM annotation a
  JOIN (SELECT user, min(at) AS first FROM plays
        WHERE coalesce(context, '') NOT IN ('listenbrainz', 'lastfm') AND coalesce(context, '') NOT LIKE 'backfill:%' AND coalesce(context, '') NOT LIKE 'file:%' GROUP BY user) f
    ON f.user = a.user
  WHERE a.kind = 'song' AND a.play_date >= f.first - 604800 AND a.play_date < f.first
  ON CONFLICT DO NOTHING;
";

/// Each owner's start on the user data file kept here, as the top lists them (`open_steps`).
pub const PLAY_QUEUES: Step = Step { name: "moving the saved play queues to their apps", run: move_old_play_queues };
pub const SNAPSHOT_PICTURES: Step = Step { name: "giving the visuals' snapshots their pictures", run: add_snapshot_pictures };
pub const PLAYLIST_ITEM_PID: Step = Step { name: "keying the playlists' lines to their songs", run: add_playlist_item_pid };
pub const SCROBBLE_OFF: Step = Step { name: "letting a listening service be switched off", run: add_scrobble_off };
pub const REQUEST_RECORD: Step = Step { name: "naming the record of each request", run: add_request_record };
pub const REVIEW_FOLDER: Step = Step { name: "keeping reviews by the copy that waited", run: add_review_folder };
pub const ANSWER_NAMES: Step = Step { name: "keeping the names in Discover's answers", run: add_answer_names };
pub const PLAYS_FOLLOWED: Step = Step { name: "marking the plays heard while following", run: add_plays_followed };
pub const ANNOTATION_OWN: Step = Step { name: "keeping one's own plays apart from followed ones", run: add_annotation_own };
pub const RELEASE_TYPES_KEPT_RULE: Step = Step { name: "keeping the release types' rule", run: add_release_types_rule };
pub const EXCLUDED_ARTISTS: Step = Step { name: "keeping the artists excluded everywhere", run: add_excluded_artists };

/// Once for a data folder, and every install has had it since 74.3.1: its event names a song by the id it had, and a merge moves
/// the play and leaves the event, so told over it would count the play again.
fn week_before_the_log(conn: &Connection) -> Result<()> {
    const WRITTEN: &str = "week_before_the_log";
    if !conn.prepare("SELECT 1 FROM meta WHERE key = ?1")?.exists([WRITTEN])? {
        conn.execute_batch(WEEK_BEFORE_THE_LOG)?;
        conn.execute("INSERT INTO meta (key, value) VALUES (?1, 'written')", [WRITTEN])?;
    }
    Ok(())
}

/// What followed songs to new ids at a fresh start (`UserData::follow_pids`): the annotations moved, and the rows left where their
/// key named two songs (T-COU-18: counted, never moved).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Followed {
    pub moved: usize,
    pub apart: usize,
}

/// Learned limits not kept: the page's version was not the one kept (another device learned meanwhile).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stale;

/// The meta key of whether the server is short of space (AL03), and its value while it is (`room::space` keeps them).
pub const SHORT_OF_SPACE: &str = "room:short-of-space";
pub const SHORT: &str = "short";

pub struct UserData {
    /// Its own number in this process (`UserData::id`).
    id: u64,
    /// Its writer and its kept readers (SCENARIOS-ST1.1).
    userdata_file: cratarr_core::db::file::UserdataFile,
    /// Whether the server is short of space, as last kept (SCENARIOS-ST1.3: health reads this, never the store): read from the
    /// meta at open, set by `room::space` each time it reads the disks.
    short: std::sync::atomic::AtomicBool,
    /// Every change of favourites, as `set_starred` makes it (`subscribe_starred`).
    starred: tokio::sync::broadcast::Sender<Starred>,
    /// Every kept change of a preference (`subscribe_preferences`).
    preferences: tokio::sync::broadcast::Sender<cratarr_domain::userdata::preferences::PreferenceChanged>,
    /// The libraries each account has off, as read (`hidden_libraries_kept`).
    hidden: std::sync::Arc<Mutex<std::collections::HashMap<String, std::sync::Arc<Vec<String>>>>>,
    /// Every artist one account's view of changed, as logged for it alone (`subscribe_artists_for`, LVA.2: a heart, an Out entry).
    artists_for: tokio::sync::broadcast::Sender<ArtistFor>,
    /// Every account whose requests a write changed (`subscribe_requests`, 0.19.4).
    requests_changed: tokio::sync::broadcast::Sender<RequestsChanged>,
}

impl UserData {
    /// Its `artists_for`, read by a handle's method (an accessor the move made).
    pub fn artists_for(&self) -> &tokio::sync::broadcast::Sender<ArtistFor> {
        &self.artists_for
    }

    /// Its `hidden`, read by a handle's method (an accessor the move made).
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    pub fn hidden(&self) -> &std::sync::Arc<Mutex<std::collections::HashMap<String, std::sync::Arc<Vec<String>>>>> {
        &self.hidden
    }

    /// Its `preferences`, read by a handle's method (an accessor the move made).
    pub fn preferences_field(&self) -> &tokio::sync::broadcast::Sender<cratarr_domain::userdata::preferences::PreferenceChanged> {
        &self.preferences
    }

    /// Its `requests_changed`, read by a handle's method (an accessor the move made).
    pub fn requests_changed_field(&self) -> &tokio::sync::broadcast::Sender<RequestsChanged> {
        &self.requests_changed
    }

    /// Its `short`, read by a handle's method (an accessor the move made).
    pub fn short_field(&self) -> &std::sync::atomic::AtomicBool {
        &self.short
    }

    /// Whether the server is short of space, as the last read of its disks kept it (SCENARIOS-ST1.3: health's, no store read).
    pub fn short_kept(&self) -> bool {
        self.short.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Its `starred`, read by a handle's method (an accessor the move made).
    pub fn starred_field(&self) -> &tokio::sync::broadcast::Sender<Starred> {
        &self.starred
    }

    /// Its `userdata_file`, read by a handle's method (an accessor the move made).
    pub fn userdata_file(&self) -> &cratarr_core::db::file::UserdataFile {
        &self.userdata_file
    }
}

/// An artist one account's view of changed (LVA.2: its heart, its Out entry), logged for it alone at `rev`: the live channel tells
/// that account's pages only (app/events.rs `changed`, `store: "userdata"`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtistFor {
    pub user: AccountId,
    pub rev: i64,
    pub artist: String,
}

/// A change of favourites (stars) as `set_starred` made it, whichever way it came: a page, a Subsonic app, Home
/// Assistant's API (the owner, 2026-10-25: a favourite said to Assist showed in the app only later). The live channel
/// tells every open page of `user` (app/events.rs `favourite`), so each heart shows it at once.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Starred {
    #[serde(skip)]
    pub user: AccountId,
    /// `song`, `album`, `artist` or `playlist`.
    pub kind: &'static str,
    /// Their ids.
    pub items: Vec<String>,
    pub on: bool,
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// One queue per account was kept before (`play_queue`); each moves to the app that saved it, the song that played
/// found by its id (the first copy: all that was known).
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
fn move_old_play_queues(conn: &Connection) -> Result<()> {
    // SE2: the playing's app_queue, play_queue written here, made as the playing.
    let _playing = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playing>();
    let old: Vec<(String, String, Option<String>, i64, i64, Option<String>)> = conn
        .prepare("SELECT user, songs, current, position_ms, changed, changed_by FROM play_queue")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (user, songs, current, position_ms, changed, by) in old {
        let current = current.and_then(|c| songs.split(',').position(|s| s == c)).map(|i| i as i64);
        conn.execute(
            "INSERT OR IGNORE INTO app_queue (user, client, songs, current, position_ms, changed) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![user, by.unwrap_or_default(), songs, current, position_ms, changed],
        )?;
        conn.execute("DELETE FROM play_queue WHERE user = ?1", [&user])?;
    }
    Ok(())
}

/// Where the user data names records, artists and labels by their ids for life, (table, column): what `top_named`,
/// `artists_named`, `records_named` and `labels_named` read.
pub const NAMING: [(&str, &str); 21] = [
    ("annotation", "item"),
    // An Out entry kept by artist (NAMES.17; ENT.5).
    ("excluded_artist", "key"),
    // A label's Out entry (LBL.7, LBL.8): kept, the label keeps its id, so the entry still names it when its music comes back.
    ("excluded_label", "label"),
    ("added", "album"),
    ("imported", "item"),
    ("album_review", "album"),
    ("album_tags", "album"),
    ("record_overrides", "album"),
    ("album_matches", "album"),
    ("album_complete", "album"),
    ("intake_heard", "album"),
    ("record_references", "album"),
    ("discogs_genres", "album"),
    ("renumber_matched", "album"),
    ("release_types", "key"),
    ("words", "subject"),
    ("words_asked", "subject"),
    ("discogs_facts", "subject"),
    ("change_at", "item"),
    ("preference", "value"),
    ("related_artists", "found"),
];

/// Where the user data's rows lie on a song by its id and carry its persistent key, (table, column, which of its rows are a
/// song's): what `carry_pids` keys (T-COU-6) and `follow_pids` follows (COU.9).
pub const ON_SONGS: [(&str, &str, &str); 5] = [
    ("annotation", "item", " AND kind = 'song'"),
    ("imported", "item", " AND kind = 'song'"),
    ("bookmark", "item", ""),
    ("plays", "song", ""),
    ("playlist_item", "track", ""),
];

/// Reviews from before a record had copies: by album alone, the key a table cannot change in place. Each stands for its
/// whole record (`NO_FOLDER`). Safe to repeat.
fn add_review_folder(conn: &Connection) -> Result<()> {
    let has: bool = conn.prepare("SELECT 1 FROM pragma_table_info('album_review') WHERE name = 'folder'")?.exists([])?;
    if !has {
        conn.execute_batch(
            "BEGIN;
             ALTER TABLE album_review RENAME TO album_review_by_album;
             CREATE TABLE album_review (album TEXT NOT NULL, folder INTEGER NOT NULL DEFAULT -1, base TEXT NOT NULL, state TEXT NOT NULL, at INTEGER NOT NULL, undo TEXT,
               name TEXT NOT NULL, album_artist TEXT NOT NULL, PRIMARY KEY (album, folder));
             INSERT INTO album_review (album, base, state, at, undo, name, album_artist) SELECT album, base, state, at, undo, name, album_artist FROM album_review_by_album;
             DROP TABLE album_review_by_album;
             CREATE INDEX IF NOT EXISTS album_review_by_base ON album_review (base);
             COMMIT;",
        )?;
    }
    Ok(())
}

/// Requests from before they named their record (0.17, C49a) get the column, empty, and its index: 0.17's step gives each its
/// record. Safe to repeat.
fn add_request_record(conn: &Connection) -> Result<()> {
    let has: bool = conn.prepare("SELECT 1 FROM pragma_table_info('request') WHERE name = 'record'")?.exists([])?;
    if !has {
        conn.execute_batch("ALTER TABLE request ADD COLUMN record INTEGER")?;
    }
    conn.execute_batch("CREATE INDEX IF NOT EXISTS request_record ON request (record)")?;
    // One open request of an account's for a record (W6, H): a second one from before the index is closed as asked twice, the
    // approved kept over the pending, the older over the newer; then the index holds it so.
    conn.execute(
        "UPDATE request SET status = 'cancelled', reason = 'Asked twice', decided_at = ?1
         WHERE record IS NOT NULL AND status IN ('pending', 'approved') AND EXISTS (SELECT 1 FROM request o WHERE o.id != request.id
           AND o.user = request.user AND o.record = request.record AND o.status IN ('pending', 'approved')
           AND (o.status = 'approved' AND request.status = 'pending' OR o.status = request.status AND o.id < request.id))",
        [now()],
    )?;
    conn.execute_batch("CREATE UNIQUE INDEX IF NOT EXISTS request_open_once ON request (user, record) WHERE record IS NOT NULL AND status IN ('pending', 'approved')")?;
    Ok(())
}

/// Listening services from before they could be switched off: on. Safe to repeat.
fn add_scrobble_off(conn: &Connection) -> Result<()> {
    // SE2: listening's scrobble_target written here, made as listening.
    let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
    let has: bool = conn.prepare("SELECT 1 FROM pragma_table_info('scrobble_target') WHERE name = 'off'")?.exists([])?;
    if !has {
        conn.execute_batch("ALTER TABLE scrobble_target ADD COLUMN off INTEGER NOT NULL DEFAULT 0")?;
    }
    Ok(())
}

/// Discover's answers from before their names were kept (0.9.3) get the columns, empty. Safe to repeat.
fn add_answer_names(conn: &Connection) -> Result<()> {
    let has: bool = conn.prepare("SELECT 1 FROM pragma_table_info('discover_answer') WHERE name = 'name'")?.exists([])?;
    if !has {
        conn.execute_batch(
            "ALTER TABLE discover_answer ADD COLUMN name TEXT; ALTER TABLE discover_answer ADD COLUMN artist_name TEXT;
             ALTER TABLE discover_answer ADD COLUMN year INTEGER; ALTER TABLE discover_answer ADD COLUMN cover TEXT;",
        )?;
    }
    Ok(())
}

/// Plays from before following (the owner, 2026-10-30) get the column: none was heard while following. Safe to repeat.
fn add_plays_followed(conn: &Connection) -> Result<()> {
    // SE2: listening's plays written here, made as listening.
    let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
    let has: bool = conn.prepare("SELECT 1 FROM pragma_table_info('plays') WHERE name = 'followed'")?.exists([])?;
    if !has {
        conn.execute_batch("ALTER TABLE plays ADD COLUMN followed INTEGER NOT NULL DEFAULT 0")?;
    }
    Ok(())
}

/// Counts from before one's own plays were kept apart from followed ones (the owner, 2026-10-30) get the columns,
/// filled from the counts: until then every counted play was one's own (a followed play was counted nowhere). Safe to
/// repeat.
fn add_annotation_own(conn: &Connection) -> Result<()> {
    let has: bool = conn.prepare("SELECT 1 FROM pragma_table_info('annotation') WHERE name = 'own_count'")?.exists([])?;
    if !has {
        conn.execute_batch(
            "ALTER TABLE annotation ADD COLUMN own_count INTEGER NOT NULL DEFAULT 0; ALTER TABLE annotation ADD COLUMN own_date INTEGER;
             UPDATE annotation SET own_count = play_count, own_date = play_date;",
        )?;
    }
    conn.execute_batch("CREATE INDEX IF NOT EXISTS annotation_own_played ON annotation (user, kind, own_date);")?;
    Ok(())
}

/// Release types from before their rule was kept get the column: rule 0. Safe to repeat.
fn add_release_types_rule(conn: &Connection) -> Result<()> {
    let has: bool = conn.prepare("SELECT 1 FROM pragma_table_info('release_types') WHERE name = 'rule'")?.exists([])?;
    if !has {
        conn.execute_batch("ALTER TABLE release_types ADD COLUMN rule INTEGER NOT NULL DEFAULT 0")?;
    }
    Ok(())
}

/// The artists an account excluded everywhere (decision 0083, the owner 2026-10-30), kept by artist and shown by name (NAMES.17):
/// `key` the artist's id (`ar-<n>`), or the key of a name no artist here has (`app::excluded_artists::key`, T-NAMES-8), with the
/// name as it was said and when; `records`, an entry the upgrade kept as its own list (OQ-DC3-6 (b)): the records it hides, `al-<n>`
/// joined by ",". A user data file from before it gets the table, empty, and the column. Safe to repeat.
fn add_excluded_artists(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS excluded_artist (
           user TEXT NOT NULL, key TEXT NOT NULL, name TEXT NOT NULL, at INTEGER NOT NULL,
           PRIMARY KEY (user, key)) WITHOUT ROWID;",
    )?;
    let has: bool = conn.prepare("SELECT 1 FROM pragma_table_info('excluded_artist') WHERE name = 'records'")?.exists([])?;
    if !has {
        conn.execute_batch("ALTER TABLE excluded_artist ADD COLUMN records TEXT")?;
    }
    Ok(())
}

/// A playlist line carries its song's persistent key (COU.9, T-COU-19), as the other rows keyed to a song do, so it follows its song
/// at a fresh start: lines from before get the column, empty until the next build fills it (`UserData::carry_pids`). Safe to repeat.
fn add_playlist_item_pid(conn: &Connection) -> Result<()> {
    // SE2: the playlists' playlist_item written here, made as the playlists.
    let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
    let has: bool = conn.prepare("SELECT 1 FROM pragma_table_info('playlist_item') WHERE name = 'pid'")?.exists([])?;
    if !has {
        conn.execute_batch("ALTER TABLE playlist_item ADD COLUMN pid TEXT")?;
    }
    Ok(())
}

/// Snapshots made before they had pictures (preview 63) get the column, empty. Safe to repeat.
fn add_snapshot_pictures(conn: &Connection) -> Result<()> {
    let has: bool = conn.prepare("SELECT 1 FROM pragma_table_info('visual_snapshot') WHERE name = 'picture'")?.exists([])?;
    if !has {
        conn.execute_batch("ALTER TABLE visual_snapshot ADD COLUMN picture TEXT")?;
    }
    Ok(())
}

/// The next user data's number (`UserData::id`).
static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl UserData {
    /// Its own number in this process, never another's: what the process-wide maps of its requests key it by. Its address is not:
    /// once it is freed, the next user data opened may lie where it lay, and would find the freed one's entries as its own.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// `file`: the database; `None` keeps it in memory. The store's own tables first, then each owner's `steps` in the order the
    /// top lists them (decision 0115 point 3), the change log's triggers on the records' views last among them.
    pub fn open_with(file: Option<&Path>, steps: &[Step]) -> Result<Self> {
        let conn = cratarr_core::db::open(file)?;
        conn.busy_timeout(Duration::from_secs(15))?;
        conn.execute_batch(SCHEMA).context("creating the user data tables")?;
        conn.execute_batch(words::SCHEMA).context("creating the words' tables")?;
        // Offline writes (0.12, decision 0087): what is counted and made once, kept 30 days.
        conn.execute_batch(offline::SCHEMA).context("keeping the plays counted and the changes made")?;
        offline::migrate(&conn).context("bringing the change log up to date")?;
        conn.execute_batch(ALBUM_HEARTS).context("moving the panel's album hearts to the albums' stars")?;
        week_before_the_log(&conn).context("writing the week before the log from the last plays")?;
        // Each owner's start on this file, in the order the top lists them (decision 0115 point 3).
        for step in steps {
            (step.run)(&conn).with_context(|| step.name)?;
        }
        let short = conn.query_row("SELECT value FROM meta WHERE key = ?1", [SHORT_OF_SPACE], |r| r.get::<_, String>(0)).optional()?.as_deref() == Some(SHORT);
        Ok(Self {
            id: NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            short: std::sync::atomic::AtomicBool::new(short),
            userdata_file: cratarr_core::db::file::UserdataFile::new(cratarr_core::db::Store::new(cratarr_domain::store::StoreName::Userdata, file, conn)?)?,
            starred: tokio::sync::broadcast::channel(64).0,
            preferences: tokio::sync::broadcast::channel(64).0,
            hidden: std::sync::Arc::default(),
            artists_for: tokio::sync::broadcast::channel(64).0,
            requests_changed: tokio::sync::broadcast::channel(64).0,
        })
    }

    /// The user data's file, for the one who opens a write on it (S11: every write function takes its file's transaction from
    /// its caller, the top opening it).
    pub fn file(&self) -> &cratarr_core::db::file::UserdataFile {
        &self.userdata_file
    }

    /// Its writer held bare, for the tests alone (SE1 by type: every write goes through `self.userdata_file.write_blocking`).
    #[cfg(any(test, feature = "test-utils"))]
    #[track_caller]
    pub fn db(&self) -> cratarr_core::db::Writing<'_> {
        self.userdata_file.writer_for_tests()
    }

    /// One of its kept readers (SCENARIOS-ST1.2), for a long read beside the writer.
    #[track_caller]
    pub fn reader(&self) -> Result<cratarr_core::db::Reading<'_>> {
        self.userdata_file.reader_blocking("userdata")
    }

    /// A reader apart from the kept ones, for a read of a whole table (`Store::reader_apart`): Radio's.
    #[track_caller]
    pub fn reader_apart(&self) -> Result<cratarr_core::db::Reading<'_>> {
        self.userdata_file.reader_apart("userdata")
    }

    /// Read-only from now on, as a disk gone read-only leaves it: nothing more is written (`PRAGMA query_only`).
    #[cfg(any(test, feature = "test-utils"))]
    pub fn read_only_for_tests(&self) {
        self.db().execute_batch("PRAGMA query_only = ON").unwrap();
    }

    pub fn meta(&self, key: &str) -> Result<Option<String>> {
        // SE2: the user data's meta here, made as the store, its file's owner.
        let _store = cratarr_core::db::owned::acting::<crate::Mark>();
        Ok(self.reader()?.query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0)).optional()?)
    }

    pub fn set_meta(&self, tx: &UserdataTx, key: &str, value: &str) -> Result<()> {
        // SE2: the user data's meta here, made as the store, its file's owner.
        let _store = cratarr_core::db::owned::acting::<crate::Mark>();
        tx.execute("INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)", params![key, value])?;
        Ok(())
    }

    /// Every change of favourites from now on (`Starred`), whoever made it.
    pub fn subscribe_starred(&self) -> tokio::sync::broadcast::Receiver<Starred> {
        self.starred.subscribe()
    }

    /// Every artist an account's view of changes from now on, for that account alone (LVA.2).
    pub fn subscribe_artists_for(&self) -> tokio::sync::broadcast::Receiver<ArtistFor> {
        self.artists_for.subscribe()
    }

    /// `WEEK_BEFORE_THE_LOG` over a test's own rows: the file has run it at its open, before they were there.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn backfill_week(&self) -> Result<()> {
        // SE2: listening's plays written here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        self.userdata_file.write_blocking(|tx| Ok(tx.execute_batch(WEEK_BEFORE_THE_LOG)?))
    }
}

pub mod parts;

/// The user data file's open steps, each its owner's (decision 0115 point 3): the top lists them in order and hands them to
/// `UserData::open_with`.
pub mod open_steps {
    pub use super::labels::OPEN as LABELS;
    pub use super::offline::{PLAYLIST_OP_WHY, RECORD_TRIGGERS};
    pub use super::overrides::OPEN as OVERRIDES;
    pub use super::playlists::OPEN as PLAYLISTS;
    pub use super::preferences::OPEN as PREFERENCES;
    pub use super::scrobbles::OPEN as SCROBBLES;
    pub use super::tags::OPEN as TAGS;
    pub use super::words::{ALBUM_COMPLETE_DISCS, HEARD_FOLDER};
    pub use super::works::OPEN as WORKS;
    pub use super::{
        ANNOTATION_OWN, ANSWER_NAMES, EXCLUDED_ARTISTS, PLAY_QUEUES, PLAYLIST_ITEM_PID, PLAYS_FOLLOWED, RELEASE_TYPES_KEPT_RULE,
        REQUEST_RECORD, REVIEW_FOLDER, SCROBBLE_OFF, SNAPSHOT_PICTURES,
    };

    /// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
    #[cfg(any(test, feature = "test-utils"))]
    pub mod testing {
        use super::*;

        /// Tests below the top: the steps in the order the top lists them (its test checks they are the same).
        pub fn for_tests() -> Vec<cratarr_core::db::step::Step> {
            vec![
                TAGS, WORKS, OVERRIDES, PLAYLIST_OP_WHY, PLAYLISTS, PREFERENCES, PLAY_QUEUES, SNAPSHOT_PICTURES, PLAYLIST_ITEM_PID,
                SCROBBLE_OFF, REQUEST_RECORD, REVIEW_FOLDER, HEARD_FOLDER, SCROBBLES, ANSWER_NAMES, PLAYS_FOLLOWED, ANNOTATION_OWN,
                RELEASE_TYPES_KEPT_RULE, ALBUM_COMPLETE_DISCS, EXCLUDED_ARTISTS, LABELS, RECORD_TRIGGERS,
            ]
        }
    }

}
pub use self::parts::annotations::{Ended, Heard, Logged, Kind, Annotation, Imported, Undone, ImportKey, ImportChange, Review};
pub use self::parts::account::{AppQueue, Bookmark};
pub use self::parts::exclusions::{AnnotationRow, UserJoined, ExcludedArtist};
pub use self::parts::library_facts::RELEASE_TYPES_RULE;
pub use self::parts::requests::Request;
pub use self::parts::requests::RequestsChanged;
pub use self::parts::bandcamp_found::is_mbid;

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    /// The annotation table as the first user data files kept it: before one's own plays were kept apart, and before any list;
    /// for the tests here and the crates' above, which take the tests reading it.
    pub const ANNOTATION_BEFORE: &str = "CREATE TABLE annotation (
               user TEXT NOT NULL, item TEXT NOT NULL, kind TEXT NOT NULL, pid TEXT,
               play_count INTEGER NOT NULL DEFAULT 0, play_date INTEGER, rating INTEGER NOT NULL DEFAULT 0,
               starred INTEGER NOT NULL DEFAULT 0, starred_at INTEGER,
               PRIMARY KEY (user, item, kind)) WITHOUT ROWID;";

    /// A fresh folder of its own (`cratarr-<name>`) and the user data file to be made in it.
    pub fn fresh(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("cratarr-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("u.db");
        (dir, file)
    }

    pub fn key() -> ImportKey<'static> {
        static ME: std::sync::LazyLock<AccountId> = std::sync::LazyLock::new(|| AccountId::from_raw("me"));
        ImportKey { account: &ME, source: "jellyfin", server_user: "u1" }
    }

    impl UserData {
        /// Tests: `open_with` the user data file's open steps as the top lists them (`open_steps::for_tests`).
        pub fn open(file: Option<&Path>) -> Result<Self> {
            Self::open_with(file, &open_steps::testing::for_tests())
        }

    }

    /// A user data on a fresh file (`fresh`'s), its tables turned back to an older form by `sql`, then opened again: it, its
    /// folder and its file.
    pub fn opened_after(name: &str, sql: &str) -> (UserData, std::path::PathBuf, std::path::PathBuf) {
        let (dir, file) = fresh(name);
        UserData::open(Some(&file)).unwrap().db().execute_batch(sql).unwrap();
        (UserData::open(Some(&file)).unwrap(), dir, file)
    }

    pub fn review(folder: i64, state: &str, at: i64) -> Review {
        Review { album: "al-1".into(), folder: cratarr_domain::ids::FolderKey::of_row(folder), state: state.into(), at, undo: None, name: "A".into(), album_artist: "B".into() }
    }
}

#[cfg(test)]
mod open_tests {
    use super::UserData;
    use crate::userdata::open_steps::testing::for_tests;

    /// The tables of the file, but SQLite's own.
    fn tables(ud: &UserData) -> Vec<String> {
        cratarr_core::db::testing::tables(&ud.db())
    }

    /// Each owner's start on the user data file is its own step, as the top lists it: its tables come from it, and the columns
    /// they gained since on a file from before; the open itself makes the store's alone.
    #[test]
    fn the_owners_starts_on_the_file_are_their_open_steps() {
        let (bare, opened) = (UserData::open_with(None, &[]).unwrap(), UserData::open_with(None, &for_tests()).unwrap());
        let (made_bare, made) = (tables(&bare), tables(&opened));
        for owned in ["album_tags", "record_overrides", "playlist", "preference", "scrobble_seen", "excluded_label", "excluded_artist"] {
            assert!(!made_bare.iter().any(|t| t == owned), "{owned} made by the open itself");
            assert!(made.iter().any(|t| t == owned), "{owned} made by its step");
        }
        assert!(made_bare.iter().any(|t| t == "annotation") && made_bare.iter().any(|t| t == "change_log"), "the store's own tables");
    }
}
