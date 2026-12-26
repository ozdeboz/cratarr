//! Listening's methods on the user data, as an extension trait the move made.

mod annotations;
pub mod artist_joins;
pub mod parts_scrobbles;
pub mod userdata_scrobbles;
use cratarr_domain::ids::AccountId;
use anyhow::Result;

use cratarr_store::userdata::UserData;
use cratarr_store::userdata::labels::ExcludedLabel;
use cratarr_discography::discography_catalogue::CatalogueLabels;
use cratarr_core::db::file::UserdataTx;
use std::collections::HashSet;
use rusqlite::params;
use rusqlite::OptionalExtension;
use cratarr_store::userdata::Starred;
use cratarr_store::userdata::now;
use crate::app::listening_data::userdata_scrobbles as scrobbles;
use cratarr_store::userdata::parts::annotations::Annotation;
use cratarr_store::userdata::parts::annotations::Ended;
use cratarr_store::userdata::parts::annotations::Heard;
use cratarr_store::userdata::parts::annotations::ImportChange;
use cratarr_store::userdata::parts::annotations::ImportKey;
use cratarr_store::userdata::parts::annotations::Imported;
use cratarr_store::userdata::parts::annotations::Kind;
use cratarr_store::userdata::parts::annotations::Logged;
use cratarr_store::userdata::parts::annotations::Undone;
use cratarr_index::index_data::annotations::tracking_in;
use cratarr_index::index_data::IndexData;
use rusqlite::Connection;
use crate::app::listening_data::userdata_scrobbles::FROM_DEVICE;

pub(crate) fn ended_as_str(ended: Ended) -> &'static str {
    match ended {
        Ended::Finished => "finished",
        Ended::Skipped => "skipped",
        Ended::Stopped => "stopped",
    }
}

pub(crate) fn kind_as_str(kind: Kind) -> &'static str {
    match kind {
        Kind::Song => "song",
        Kind::Album => "album",
        Kind::Artist => "artist",
        Kind::Playlist => "playlist",
        Kind::Label => "label",
    }
}

/// Forgets the hand-overs' ids older than `cut` (epoch s).
pub fn forget_old_scrobble_seen(conn: &Connection, cut: i64) -> Result<usize> {
    // SE2: listening's scrobble_seen written here, made as listening.
    let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
    Ok(conn.execute("DELETE FROM scrobble_seen WHERE at < ?1", [cut])?)
}

/// Forgets the ids of the plays counted before `cut` (epoch s): no device sends one again by then.
pub fn forget_old_plays_seen(conn: &Connection, cut: i64) -> Result<usize> {
    // SE2: listening's play_seen written here, made as listening.
    let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
    Ok(conn.execute("DELETE FROM play_seen WHERE at < ?1", [cut])?)
}

/// An account's play history forgotten: its plays, its counts (a rating and a heart stay), and what waits to be scrobbled.
/// How many plays went.
pub fn forget_plays(conn: &Connection, user: &AccountId) -> Result<usize> {
    // SE2: listening's tables written here, made as listening.
    let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
    let removed = conn.execute("DELETE FROM plays WHERE user = ?1", [user.as_str()])?;
    conn.execute("UPDATE annotation SET play_count = 0, play_date = NULL, own_count = 0, own_date = NULL WHERE user = ?1", [user.as_str()])?;
    conn.execute("DELETE FROM annotation WHERE user = ?1 AND play_count = 0 AND rating = 0 AND starred = 0", [user.as_str()])?;
    conn.execute("DELETE FROM scrobble_queue WHERE user = ?1", [user.as_str()])?;
    Ok(removed)
}

/// An account's heart of `label` as given: since `at` (epoch s), or none. The caller logs it.
pub fn put_label_heart(conn: &Connection, user: &AccountId, label: &str, at: Option<i64>) -> Result<()> {
    // SE2: the heart's annotation row made as its owner's.
    let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
    match at {
        Some(at) => conn
            .prepare_cached(
                "INSERT INTO annotation (user, item, kind, starred, starred_at) VALUES (?1, ?2, 'label', 1, ?3)
                 ON CONFLICT (user, item, kind) DO UPDATE SET starred = 1, starred_at = excluded.starred_at",
            )?
            .execute(params![user.as_str(), label, at])?,
        None => conn.prepare_cached("UPDATE annotation SET starred = 0, starred_at = NULL WHERE user = ?1 AND item = ?2 AND kind = 'label'")?.execute(params![user.as_str(), label])?,
    };
    Ok(())
}

/// What listening asks of the user data.
pub trait ListeningData {
    /// Answers when the database can be read. For the health check.
    fn health(&self) -> Result<()>;

    /// A cheap summary of a person's own words (the owner, 2026-12-07: they rebuild the crate facts at once): the household's album
    /// tags, each track's words set by hand, and the Catalogue sheet's choices (kinds written, sources switched off, aliases).
    fn hand_words_stamp(&self) -> Result<i64>;
}

/// An account's hearts, ratings and counts, by item.
pub trait UserDataAnnotations {
    /// Each of these artists' rows across every account (`ar-<n>`): how many star it, rate it, and its plays counted. Blocking.
    fn artist_rows(&self, artists: &[String]) -> Result<std::collections::BTreeMap<String, (u64, u64, u64)>>;

    /// The annotations of several items of one kind, by item; items without any are left out.
    fn get(&self, user: &AccountId, kind: Kind, items: &[String]) -> Result<std::collections::HashMap<String, Annotation>>;

    /// Stars or unstars items. Safe to repeat: a star keeps its first time.
    fn set_starred(&self, tx: &UserdataTx, user: &AccountId, kind: Kind, items: &[String], on: bool) -> Result<()>;

    /// Every item of one kind a user played or rated, with its annotation (the Library's orders and filters by plays
    /// and rating; the picks read its own plays): one read for all of them.
    fn used(&self, user: &AccountId, kind: Kind) -> Result<std::collections::HashMap<String, Annotation>>;

    /// The items of one kind a user starred, newest star first.
    fn starred(&self, user: &AccountId, kind: Kind) -> Result<Vec<String>>;

    /// Albums in one of the orders only user data decides (`getAlbumList2`): `starred` (newest star first),
    /// `frequent` (most played), `recent` (last played), `highest` (best rated).
    fn album_list(&self, user: &AccountId, order: &str, size: usize, offset: usize) -> Result<Vec<String>>;

    fn set_rating(&self, tx: &UserdataTx, user: &AccountId, kind: Kind, item: &str, rating: u8) -> Result<()>;

    /// Sets an item's whole annotation for a user (a song taking over another's data, decision 0013), its own plays
    /// never more than all of them. Safe to repeat.
    fn set_annotation(&self, tx: &UserdataTx, user: &AccountId, kind: Kind, item: &str, pid: Option<&str>, a: &Annotation) -> Result<()>;
}

/// What an account played and heard.
pub trait UserDataPlays {
    /// Which of these plays were counted.
    fn plays_seen(&self, ids: &[String]) -> Result<HashSet<String>>;

    /// Plays counted, by id, and when they came (epoch s). Safe to repeat.
    fn add_plays_seen(&self, tx: &UserdataTx, seen: &[(String, i64)]) -> Result<()>;

    /// One play of a song, counted on the song, its album and its artists in one go, as Navidrome's play tracker does.
    /// `at`: when it was played, epoch seconds.
    fn count_play(&self, tx: &UserdataTx, user: &AccountId, song: (&str, &str), album: &str, artists: &[String], at: i64) -> Result<()>;

    /// A track heard (decision 0064): a row in the log and, when it counts as a play (0022), the play counted on the
    /// song, its album and its artists, together; as one's own too unless heard while following. A report with an
    /// `event` already in the log changes nothing; false then.
    fn record(&self, tx: &UserdataTx, user: &AccountId, song: (&str, &str), album: &str, artists: &[String], h: &Heard) -> Result<bool>;

    /// An import from `context` undone (decision 0067): its listens out of the user's history. They never counted, so
    /// the counts stay. How many.
    fn forget_heard(&self, tx: &UserdataTx, user: &AccountId, context: &str) -> Result<usize>;

    /// What a user heard from `since` on (epoch seconds), oldest first (decision 0064).
    fn heard_since(&self, user: &AccountId, since: i64) -> Result<Vec<Logged>>;

    /// When a user's log starts being told as it happens: their first row's time that a player told (an import from
    /// elsewhere, `listenbrainz` and `lastfm`, and the week written from the last plays, `backfill:…`, leave gaps); none before they
    /// heard anything since it exists.
    fn heard_from(&self, user: &AccountId) -> Result<Option<i64>>;

    /// The tracks any account holds a play, a heart or a rating on, as served: what is worth finding again on Health's Missing list.
    fn songs_held(&self) -> Result<std::collections::HashSet<String>>;

    /// Every song a user has played at least once (a crate's unplayed tracks are the others).
    fn played(&self, user: &AccountId) -> Result<std::collections::HashSet<String>>;

    /// Every song a user played: its play count and when it was last played (the playlists' table, decision 0042).
    fn song_plays(&self, user: &AccountId) -> Result<std::collections::HashMap<String, (u32, Option<i64>)>>;

    /// Every song a user played as their own (none heard while following another): its own plays and the last of them,
    /// for what picks (Home's New for you and looks back).
    fn own_song_plays(&self, user: &AccountId) -> Result<std::collections::HashMap<String, (u32, Option<i64>)>>;

    /// What changes when a user plays anything (how many songs, how many plays, the latest): a cache's key.
    fn plays_print(&self, user: &AccountId) -> Result<(i64, i64, i64)>;

    /// Each song's play count and when it was last played, for a user (the panel's orders).
    fn play_stats(&self, user: &AccountId, songs: &[String]) -> Result<std::collections::HashMap<String, (u32, Option<i64>)>>;
}

/// What an account left out everywhere.
pub trait UserDataLeftOut {
    /// The labels `user` put out everywhere, the newest first.
    fn excluded_label_list(&self, user: &AccountId) -> Result<Vec<ExcludedLabel>>;

    /// What `user` left out everywhere, as every pick reads it once per pick (decision 0083; LBL.7, T-DC3-23): its artists' entries
    /// (`excluded_artists`), the labels it put out by their ids (`la-<n>`, matched against a file's record's labels by the rules'
    /// `excluded_labels::out_of`), and every record tied to one of those labels now (`al-<n>`, for a pick that reads a record and not a
    /// file's facts: Home's albums, Discover's cards), so a record tied later is out from the moment it is tied. Never by a name.
    /// `cat`: the catalogue the labels' records are read in. Blocking.
    fn out_everywhere(&self, user: &str, cat: &cratarr_store::catalogue::Catalogue) -> Result<std::collections::HashSet<String>>;

    /// The labels `user` put out everywhere, by their ids, as every pick reads them (`excluded_labels::out_of`).
    fn excluded_labels(&self, user: &AccountId) -> Result<std::collections::HashSet<String>>;

    /// What `user` excluded everywhere, as every pick reads it once per pick (`excluded_artists::out_of`): each entry's artist id or
    /// name's key, and an entry kept as its own list's records in its place.
    ///
    /// I2's red: a playlist's name where an account belongs doesn't compile (AccountId has no Borrow, AsRef or Deref):
    ///
    /// ```compile_fail
    /// # use cratarr_listening::app::listening_data::UserDataLeftOut;
    /// # fn f(ud: &cratarr_store::userdata::UserData) {
    /// let playlist = String::from("Evening");
    /// let _ = ud.excluded_artists(&playlist);
    /// # }
    /// ```
    ///
    /// and with an account it does:
    ///
    /// ```
    /// # use cratarr_listening::app::listening_data::UserDataLeftOut;
    /// # fn f(ud: &cratarr_store::userdata::UserData) {
    /// let ann = cratarr_domain::ids::AccountId::from_raw("ann");
    /// let _ = ud.excluded_artists(&ann);
    /// # }
    /// ```
    fn excluded_artists(&self, user: &AccountId) -> Result<std::collections::HashSet<String>>;
}

/// Another server's listening brought in, and its Undo.
pub trait UserDataImports {
    /// The import choices kept for sources whose id starts with `prefix` (the Subsonic servers imported from, decision
    /// 0067): (source, choice).
    fn import_choices(&self, prefix: &str) -> Result<Vec<(String, String)>>;

    /// What earlier imports brought in for these items, by item; items never imported are left out.
    fn imported(&self, key: ImportKey, kind: Kind, items: &[String]) -> Result<std::collections::HashMap<String, Imported>>;

    /// Every item of one kind an earlier import left starred, with what it brought in.
    fn imported_starred(&self, key: ImportKey, kind: Kind) -> Result<Vec<(String, Imported)>>;

    /// Applies an import's changes to `key.account`'s annotations and keeps what the server said, all or nothing.
    /// Annotations keep Navidrome's shape: plays add up, last played is the later one, a star keeps its first time.
    /// Imported plays are one's own.
    fn apply_import(&self, tx: &UserdataTx, key: ImportKey, changes: &[ImportChange]) -> Result<()>;

    /// The choices of the last import from a source (the page's JSON), to offer them again.
    /// An import undone as a whole (decision 0067): the plays it added taken off the song, its album and artists
    /// (`groups` names them), the stars and ratings it set taken away where they are still as it set them, and what it
    /// remembered forgotten, so a next import starts afresh. Last played and added dates stay. All or nothing.
    fn undo_import(&self, key: ImportKey, groups: impl Fn(&str) -> Option<(String, Vec<String>)>) -> Result<Undone>;
}

/// The listening services: their sign-in and the plays that wait.
pub trait UserDataScrobbles {
    /// A listening service connected (or connected again) for `user`: its account there and what it signs in with.
    fn set_scrobble_target(&self, tx: &UserdataTx, user: &AccountId, target: &str, name: &str, secret: &str) -> Result<()>;

    /// A listening service switched on or off (its sign-in kept): off, nothing more is queued for it, and what waits
    /// stays until it is on again.
    fn set_scrobble_on(&self, tx: &UserdataTx, user: &AccountId, target: &str, on: bool) -> Result<bool>;

    /// A listening service disconnected: it and its waiting plays go.
    fn forget_scrobble_target(&self, tx: &UserdataTx, user: &AccountId, target: &str) -> Result<()>;

    /// A user's listening services, each with how many plays wait.
    fn scrobble_targets(&self, user: &AccountId) -> Result<Vec<parts_scrobbles::ScrobbleTarget>>;

    /// What a user's service signs in with (JSON), while it is on and not stopped.
    fn scrobble_secret(&self, user: &AccountId, target: &str) -> Result<Option<String>>;

    /// What a user's service signs in with (JSON), stopped or not: to sign in again with what was given before.
    fn scrobble_secret_any(&self, user: &AccountId, target: &str) -> Result<Option<String>>;

    /// Plays due to be sent now, oldest first, of services not stopped.
    fn due_scrobbles(&self, now: i64, limit: usize) -> Result<Vec<parts_scrobbles::Queued>>;

    /// Plays sent (or gone): out of the queue.
    fn scrobbled(&self, tx: &UserdataTx, ids: &[i64]) -> Result<()>;

    /// Plays not sent this time: tried again at `next`, `why` kept.
    fn scrobbles_wait(&self, tx: &UserdataTx, ids: &[i64], next: i64, why: &str) -> Result<()>;

    /// A service's login refused: it stops (its plays wait) until connected again.
    fn scrobble_broken(&self, tx: &UserdataTx, user: &AccountId, target: &str, why: &str) -> Result<()>;

    /// The plays waiting to be sent for an account, taken away (its play history switched off).
    fn forget_scrobbles(&self, tx: &UserdataTx, user: &AccountId) -> Result<usize>;

    /// Where `user`'s plays are scrobbled from.
    fn scrobble_way(&self, user: &AccountId) -> Result<userdata_scrobbles::Way>;

    /// Other servers' plays handed over by a device, queued for each service the account connected (Last.fm's only
    /// within its 14 days), each once by its id. Refused (none queued) unless the account scrobbles through the server
    /// with tracking on: the caller asks first.
    fn hand_over(&self, tx: &UserdataTx, user: &AccountId, plays: &[userdata_scrobbles::Named], now: i64) -> Result<userdata_scrobbles::Handed>;

    /// The services whose keys went for accounts that scrobble from each device, once the server sent what it held
    /// for them (decision 0091: the queue first, then the keys, for good). As (account, service).
    fn keys_sent(&self, tx: &UserdataTx) -> Result<Vec<(String, String)>>;
}

impl ListeningData for UserData {
    fn health(&self) -> Result<()> {
        // SE2: the listening's annotation read here, made as the listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        self.reader()?.query_row("SELECT count(*) FROM annotation", [], |r| r.get::<_, i64>(0))?;
        Ok(())
    }

    fn hand_words_stamp(&self) -> Result<i64> {
        let db = self.reader()?;
        let (tags, tagged): (i64, i64) = db.query_row("SELECT count(*), coalesce(max(at), 0) FROM album_tags", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
        // A track's own words, and the Catalogue sheet's choices (sources switched off, aliases: `words:` choices).
        let (own, owned): (i64, i64) = db.query_row("SELECT count(*), coalesce(max(at), 0) FROM track_words", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let choices: String = db.query_row("SELECT coalesce(group_concat(source || '=' || choice, ';'), '') FROM import_choices WHERE source LIKE 'words:%'", [], |r| r.get(0))?;
        let chosen = choices.bytes().fold(0i64, |h, b| h.wrapping_mul(131).wrapping_add(i64::from(b)));
        Ok(tags
            .wrapping_mul(31)
            .wrapping_add(tagged)
            .wrapping_mul(31)
            .wrapping_add(own)
            .wrapping_mul(31)
            .wrapping_add(owned)
            .wrapping_mul(31)
            .wrapping_add(chosen))
    }
}

impl UserDataAnnotations for UserData {
    fn artist_rows(&self, artists: &[String]) -> Result<std::collections::BTreeMap<String, (u64, u64, u64)>> {
        // SE2: the listening's annotation read here, made as the listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT count(CASE WHEN starred <> 0 THEN 1 END), count(CASE WHEN rating > 0 THEN 1 END), coalesce(sum(play_count), 0) FROM annotation WHERE kind = 'artist' AND item = ?1")?;
        let mut out = std::collections::BTreeMap::new();
        for a in artists {
            let row: (i64, i64, i64) = st.query_row([a], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            out.insert(a.clone(), (row.0 as u64, row.1 as u64, row.2 as u64));
        }
        Ok(out)
    }

    fn get(&self, user: &AccountId, kind: Kind, items: &[String]) -> Result<std::collections::HashMap<String, Annotation>> {
        // SE2: the listening's annotation read here, made as the listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(
            "SELECT play_count, play_date, rating, starred, starred_at, own_count, own_date FROM annotation WHERE user = ?1 AND kind = ?2 AND item = ?3",
        )?;
        let mut out = std::collections::HashMap::new();
        for item in items {
            let a = st
                .query_row(params![user.as_str(), crate::app::listening_data::kind_as_str(kind), item], |r| {
                    Ok(Annotation {
                        play_count: r.get::<_, i64>(0)?.max(0) as u32,
                        play_date: r.get(1)?,
                        rating: r.get::<_, i64>(2)?.clamp(0, 5) as u8,
                        starred_at: if r.get::<_, i64>(3)? != 0 { Some(r.get::<_, Option<i64>>(4)?.unwrap_or(0)) } else { None },
                        own_count: r.get::<_, i64>(5)?.max(0) as u32,
                        own_date: r.get(6)?,
                    })
                })
                .optional()?;
            if let Some(a) = a {
                out.insert(item.clone(), a);
            }
        }
        Ok(out)
    }

    fn set_starred(&self, tx: &UserdataTx, user: &AccountId, kind: Kind, items: &[String], on: bool) -> Result<()> {
        // SE2: the listening's annotation written here, made as the listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        // SE1 by type: every item in its caller's transaction; told once it commits.
        let mut st = tx.prepare_cached(
            "INSERT INTO annotation (user, item, kind, starred, starred_at) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (user, item, kind) DO UPDATE SET
                   starred = excluded.starred,
                   starred_at = CASE WHEN excluded.starred = 0 THEN NULL WHEN annotation.starred = 1 THEN annotation.starred_at ELSE excluded.starred_at END",
        )?;
        for item in items {
            st.execute(params![user.as_str(), item, crate::app::listening_data::kind_as_str(kind), on, on.then(now)])?;
        }
        // Told once written; nobody listening is no error.
        let (starred, told) = (self.starred_field().clone(), Starred { user: AccountId::from_raw(user.to_string()) /* I2: store next */, kind: crate::app::listening_data::kind_as_str(kind), items: items.to_vec(), on });
        tx.after_commit(move || {
            let _ = starred.send(told);
        });
        Ok(())
    }

    fn used(&self, user: &AccountId, kind: Kind) -> Result<std::collections::HashMap<String, Annotation>> {
        // SE2: the listening's annotation read here, made as the listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        // Its play history off (0.9.5): only what it rated, nothing of what it played.
        let keeps = self.tracking(user);
        let db = self.reader()?;
        let mut st = db.prepare_cached(
            "SELECT item, play_count, play_date, rating, starred, starred_at, own_count, own_date FROM annotation
             WHERE user = ?1 AND kind = ?2 AND (play_count > 0 OR play_date IS NOT NULL OR rating > 0)",
        )?;
        let rows = st.query_map(params![user.as_str(), crate::app::listening_data::kind_as_str(kind)], |r| {
            Ok((
                r.get::<_, String>(0)?,
                Annotation {
                    play_count: r.get::<_, i64>(1)?.max(0) as u32,
                    play_date: r.get(2)?,
                    rating: r.get::<_, i64>(3)?.clamp(0, 5) as u8,
                    starred_at: if r.get::<_, i64>(4)? != 0 { Some(r.get::<_, Option<i64>>(5)?.unwrap_or(0)) } else { None },
                    own_count: r.get::<_, i64>(6)?.max(0) as u32,
                    own_date: r.get(7)?,
                },
            ))
        })?;
        let all: std::collections::HashMap<String, Annotation> = rows.collect::<rusqlite::Result<_>>()?;
        Ok(match keeps {
            true => all,
            false => all
                .into_iter()
                .filter(|(_, a)| a.rating > 0)
                .map(|(k, a)| (k, Annotation { play_count: 0, play_date: None, own_count: 0, own_date: None, ..a }))
                .collect(),
        })
    }

    fn starred(&self, user: &AccountId, kind: Kind) -> Result<Vec<String>> {
        // SE2: the listening's annotation read here, made as the listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(
            "SELECT item FROM annotation WHERE user = ?1 AND kind = ?2 AND starred = 1 ORDER BY starred_at DESC, item",
        )?;
        let rows = st.query_map(params![user.as_str(), crate::app::listening_data::kind_as_str(kind)], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn album_list(&self, user: &AccountId, order: &str, size: usize, offset: usize) -> Result<Vec<String>> {
        // SE2: the listening's annotation read here, made as the listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let (filter, by) = match order {
            "starred" => ("starred = 1", "starred_at DESC"),
            "frequent" => ("play_count > 0", "play_count DESC, play_date DESC"),
            "recent" => ("play_date IS NOT NULL", "play_date DESC"),
            _ => ("rating > 0", "rating DESC, starred_at DESC"),
        };
        let db = self.reader()?;
        let mut st = db.prepare(&format!(
            "SELECT item FROM annotation WHERE user = ?1 AND kind = 'album' AND {filter} ORDER BY {by}, item LIMIT ?2 OFFSET ?3"
        ))?;
        let rows = st.query_map(params![user.as_str(), size as i64, offset as i64], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn set_rating(&self, tx: &UserdataTx, user: &AccountId, kind: Kind, item: &str, rating: u8) -> Result<()> {
        // SE2: the listening's annotation written here, made as the listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        tx.execute(
            "INSERT INTO annotation (user, item, kind, rating) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (user, item, kind) DO UPDATE SET rating = excluded.rating",
            params![user.as_str(), item, crate::app::listening_data::kind_as_str(kind), rating.min(5)],
        )?;
        Ok(())
    }

    fn set_annotation(&self, tx: &UserdataTx, user: &AccountId, kind: Kind, item: &str, pid: Option<&str>, a: &Annotation) -> Result<()> {
        // SE2: the listening's annotation written here, made as the listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        tx.execute(
            "INSERT INTO annotation (user, item, kind, pid, play_count, play_date, rating, starred, starred_at, own_count, own_date)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT (user, item, kind) DO UPDATE SET pid = coalesce(excluded.pid, annotation.pid),
               play_count = excluded.play_count, play_date = excluded.play_date, rating = excluded.rating,
               starred = excluded.starred, starred_at = excluded.starred_at,
               own_count = excluded.own_count, own_date = excluded.own_date",
            params![
                user.as_str(),
                item,
                crate::app::listening_data::kind_as_str(kind),
                pid,
                a.play_count,
                a.play_date,
                a.rating,
                a.starred_at.is_some(),
                a.starred_at,
                a.own_count.min(a.play_count),
                a.own_date
            ],
        )?;
        Ok(())
    }
}

impl UserDataPlays for UserData {
    fn plays_seen(&self, ids: &[String]) -> Result<HashSet<String>> {
        // SE2: listening's play_seen read here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT 1 FROM play_seen WHERE id = ?1")?;
        let mut out = HashSet::new();
        for id in ids {
            if st.exists([id])? {
                out.insert(id.clone());
            }
        }
        Ok(out)
    }

    fn add_plays_seen(&self, tx: &UserdataTx, seen: &[(String, i64)]) -> Result<()> {
        // SE2: listening's play_seen written here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        {
            let mut st = tx.prepare_cached("INSERT OR IGNORE INTO play_seen (id, at) VALUES (?1, ?2)")?;
            for (id, at) in seen {
                st.execute(params![id, at])?;
            }
        }
        Ok(())
    }

    fn count_play(&self, tx: &UserdataTx, user: &AccountId, song: (&str, &str), album: &str, artists: &[String], at: i64) -> Result<()> {
        self.record(tx, user, song, album, artists, &Heard::counted(at)).map(|_| ())
    }

    fn record(&self, tx: &UserdataTx, user: &AccountId, song: (&str, &str), album: &str, artists: &[String], h: &Heard) -> Result<bool> {
        // SE2: listening's plays, scrobble_queue written here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        // Its play history off (0.9.5): nothing written, whoever brings it (a player, an import).
        if !tracking_in(tx, user) {
            return Ok(false);
        }
        let added = tx.execute(
            "INSERT INTO plays (user, song, pid, at, heard_secs, length_secs, ended, counted, player, output, context, event, followed)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13) ON CONFLICT DO NOTHING",
            params![user.as_str(), song.0, song.1, h.at, h.heard_secs, h.length_secs, crate::app::listening_data::ended_as_str(h.ended), h.counts, h.player, h.output, h.context, h.event, h.followed],
        )?;
        if added == 0 {
            return Ok(false);
        }
        // A counted play goes to the listening services the user connected (app::scrobble), queued in the same
        // transaction (decision 0068), once heard past their floor (`scrobble::scrobbles`: a tap's cut after a second
        // counts here, never there). Imported listens never count, so none of them goes back. Nothing is queued for an
        // account that scrobbles from each device (decision 0091).
        if h.counts && cratarr_rules::scrobble::scrobbles(h.heard_secs, h.length_secs) {
            tx.execute(
                &format!(
                    "INSERT INTO scrobble_queue (user, target, song, at) SELECT ?1, target, ?2, ?3 FROM scrobble_target
                         WHERE user = ?1 AND broken IS NULL AND off = 0 AND NOT {}",
                    scrobbles::FROM_DEVICE
                ),
                params![user.as_str(), song.0, h.at],
            )?;
        }
        // Heard while following (the owner, 2026-10-30): counted, but not as one's own, which the picks read.
        if h.counts {
            let (at, own) = (h.at, i64::from(!h.followed));
            let mut st = tx.prepare_cached(
                "INSERT INTO annotation (user, item, kind, pid, play_count, play_date, own_count, own_date)
                     VALUES (?1, ?2, ?3, ?4, 1, ?5, ?6, CASE WHEN ?6 > 0 THEN ?5 END)
                     ON CONFLICT (user, item, kind) DO UPDATE SET play_count = annotation.play_count + 1,
                       play_date = max(coalesce(annotation.play_date, 0), excluded.play_date),
                       own_count = annotation.own_count + excluded.own_count,
                       own_date = CASE WHEN excluded.own_date IS NULL THEN annotation.own_date
                         ELSE max(coalesce(annotation.own_date, 0), excluded.own_date) END,
                       pid = coalesce(excluded.pid, annotation.pid)",
            )?;
            st.execute(params![user.as_str(), song.0, crate::app::listening_data::kind_as_str(Kind::Song), song.1, at, own])?;
            st.execute(params![user.as_str(), album, crate::app::listening_data::kind_as_str(Kind::Album), Option::<String>::None, at, own])?;
            for a in artists {
                st.execute(params![user.as_str(), a, crate::app::listening_data::kind_as_str(Kind::Artist), Option::<String>::None, at, own])?;
            }
        }
        Ok(true)
    }

    fn forget_heard(&self, tx: &UserdataTx, user: &AccountId, context: &str) -> Result<usize> {
        // SE2: listening's plays written here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        Ok(tx.execute("DELETE FROM plays WHERE user = ?1 AND context = ?2 AND counted = 0", params![user.as_str(), context])?)
    }

    fn heard_since(&self, user: &AccountId, since: i64) -> Result<Vec<Logged>> {
        // SE2: listening's plays read here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        // Its play history off (0.9.5): Insights' listening, the taste and the rest read nothing.
        if !self.tracking(user) {
            return Ok(Vec::new());
        }
        let db = self.reader()?;
        let mut st = db.prepare_cached(
            "SELECT song, at, heard_secs, length_secs, ended, counted, context, followed FROM plays WHERE user = ?1 AND at >= ?2 ORDER BY at",
        )?;
        let rows = st.query_map(params![user.as_str(), since], annotations::logged)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn heard_from(&self, user: &AccountId) -> Result<Option<i64>> {
        // SE2: listening's plays read here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        Ok(self.reader()?.query_row(
            "SELECT min(at) FROM plays WHERE user = ?1 AND coalesce(context, '') NOT IN ('listenbrainz', 'lastfm') AND coalesce(context, '') NOT LIKE 'backfill:%' AND coalesce(context, '') NOT LIKE 'file:%'",
            [user.as_str()],
            |r| r.get(0),
        )?)
    }

    fn songs_held(&self) -> Result<std::collections::HashSet<String>> {
        // SE2: listening's plays read here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT item FROM annotation WHERE kind = 'song' AND (play_count > 0 OR starred != 0 OR rating > 0) UNION SELECT song FROM plays")?;
        let rows = st.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn played(&self, user: &AccountId) -> Result<std::collections::HashSet<String>> {
        // SE2: the listening's annotation read here, made as the listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT item FROM annotation WHERE user = ?1 AND kind = ?2 AND play_count > 0")?;
        let rows = st.query_map(params![user.as_str(), crate::app::listening_data::kind_as_str(Kind::Song)], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn song_plays(&self, user: &AccountId) -> Result<std::collections::HashMap<String, (u32, Option<i64>)>> {
        // SE2: the listening's annotation read here, made as the listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT item, play_count, play_date FROM annotation WHERE user = ?1 AND kind = ?2 AND play_count > 0")?;
        let rows = st.query_map(params![user.as_str(), crate::app::listening_data::kind_as_str(Kind::Song)], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, i64>(1)?.max(0) as u32, r.get(2)?))))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn own_song_plays(&self, user: &AccountId) -> Result<std::collections::HashMap<String, (u32, Option<i64>)>> {
        // SE2: the listening's annotation read here, made as the listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT item, own_count, own_date FROM annotation WHERE user = ?1 AND kind = ?2 AND own_count > 0")?;
        let rows = st.query_map(params![user.as_str(), crate::app::listening_data::kind_as_str(Kind::Song)], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, i64>(1)?.max(0) as u32, r.get(2)?))))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn plays_print(&self, user: &AccountId) -> Result<(i64, i64, i64)> {
        // SE2: the listening's annotation read here, made as the listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let db = self.reader()?;
        Ok(db.query_row(
            "SELECT count(*), total(play_count), COALESCE(max(play_date), 0) FROM annotation WHERE user = ?1 AND kind = ?2 AND play_count > 0",
            params![user.as_str(), crate::app::listening_data::kind_as_str(Kind::Song)],
            |r| Ok((r.get(0)?, r.get::<_, f64>(1)? as i64, r.get(2)?)),
        )?)
    }

    fn play_stats(&self, user: &AccountId, songs: &[String]) -> Result<std::collections::HashMap<String, (u32, Option<i64>)>> {
        // SE2: the listening's annotation read here, made as the listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT play_count, play_date FROM annotation WHERE user = ?1 AND kind = ?2 AND item = ?3")?;
        let mut out = std::collections::HashMap::new();
        for song in songs {
            if out.contains_key(song) {
                continue;
            }
            if let Some(v) = st
                .query_row(params![user.as_str(), crate::app::listening_data::kind_as_str(Kind::Song), song], |r| Ok((r.get::<_, i64>(0)?.max(0) as u32, r.get::<_, Option<i64>>(1)?)))
                .optional()?
            {
                out.insert(song.clone(), v);
            }
        }
        Ok(out)
    }
}

impl UserDataLeftOut for UserData {
    fn excluded_label_list(&self, user: &AccountId) -> Result<Vec<ExcludedLabel>> {
        // SE2: the crates' tables read here, made as the crates.
        let _crates = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Crates>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT label, at FROM excluded_label WHERE user = ?1 ORDER BY at DESC, label")?;
        let rows = st.query_map([user.as_str()], |r| Ok(ExcludedLabel { label: r.get(0)?, at: r.get(1)? }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn out_everywhere(&self, user: &str, cat: &cratarr_store::catalogue::Catalogue) -> Result<std::collections::HashSet<String>> {
        let mut out = self.excluded_artists(&AccountId::from_raw(user) /* I2: served next */)?;
        let labels = self.excluded_labels(&AccountId::from_raw(user) /* I2: served next */)?;
        if !labels.is_empty() {
            let numbers: Vec<i64> = labels.iter().filter_map(|l| cratarr_domain::ids::served::label_number(l)).collect();
            out.extend(cat.records_of_labels(&numbers)?.into_iter().map(cratarr_domain::ids::served::record));
        }
        out.extend(labels);
        Ok(out)
    }

    fn excluded_labels(&self, user: &AccountId) -> Result<std::collections::HashSet<String>> {
        Ok(self.excluded_label_list(user)?.into_iter().map(|l| l.label).collect())
    }

    fn excluded_artists(&self, user: &AccountId) -> Result<std::collections::HashSet<String>> {
        // SE2: the crates' tables read here, made as the crates.
        let _crates = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Crates>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT key, records FROM excluded_artist WHERE user = ?1")?;
        let mut out = std::collections::HashSet::new();
        for row in st.query_map([user.as_str()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)))? {
            match row? {
                (_, Some(list)) => out.extend(list.split(',').filter(|s| !s.is_empty()).map(str::to_string)),
                (key, None) => {
                    out.insert(key);
                }
            }
        }
        Ok(out)
    }
}

impl UserDataImports for UserData {
    fn import_choices(&self, prefix: &str) -> Result<Vec<(String, String)>> {
        // SE2: listening's import_choices read here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT source, choice FROM import_choices WHERE substr(source, 1, length(?1)) = ?1 ORDER BY source")?;
        let rows = st.query_map([prefix], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn imported(&self, key: ImportKey, kind: Kind, items: &[String]) -> Result<std::collections::HashMap<String, Imported>> {
        // SE2: listening's imported read here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(
            "SELECT server_item, plays, played, starred, rating FROM imported
             WHERE account = ?1 AND source = ?2 AND server_user = ?3 AND kind = ?4 AND item = ?5",
        )?;
        let mut out = std::collections::HashMap::new();
        for item in items {
            if let Some(i) = st.query_row(params![key.account.as_str(), key.source, key.server_user, crate::app::listening_data::kind_as_str(kind), item], annotations::imported_of).optional()? {
                out.insert(item.clone(), i);
            }
        }
        Ok(out)
    }

    fn imported_starred(&self, key: ImportKey, kind: Kind) -> Result<Vec<(String, Imported)>> {
        // SE2: listening's imported read here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(
            "SELECT item, server_item, plays, played, starred, rating FROM imported
             WHERE account = ?1 AND source = ?2 AND server_user = ?3 AND kind = ?4 AND starred = 1 ORDER BY item",
        )?;
        let rows = st.query_map(params![key.account.as_str(), key.source, key.server_user, crate::app::listening_data::kind_as_str(kind)], |r| {
            let mut i = Imported { server_item: r.get(1)?, ..Imported::default() };
            i.plays = r.get::<_, i64>(2)?.max(0) as u32;
            i.played = r.get(3)?;
            i.starred = r.get::<_, i64>(4)? != 0;
            i.rating = r.get::<_, i64>(5)?.clamp(0, 5) as u8;
            Ok((r.get::<_, String>(0)?, i))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    #[expect(clippy::excessive_nesting, reason = "over the limit when it was set (decision 0117)")]
    fn apply_import(&self, tx: &UserdataTx, key: ImportKey, changes: &[ImportChange]) -> Result<()> {
        // SE2: listening's imported written here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let user = key.account;
        {
            let mut plays = tx.prepare_cached(
                "INSERT INTO annotation (user, item, kind, pid, play_count, play_date, own_count, own_date) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?5, ?6)
                     ON CONFLICT (user, item, kind) DO UPDATE SET play_count = annotation.play_count + excluded.play_count,
                       play_date = CASE WHEN excluded.play_date IS NULL THEN annotation.play_date
                         ELSE max(coalesce(annotation.play_date, 0), excluded.play_date) END,
                       own_count = annotation.own_count + excluded.own_count,
                       own_date = CASE WHEN excluded.own_date IS NULL THEN annotation.own_date
                         ELSE max(coalesce(annotation.own_date, 0), excluded.own_date) END,
                       pid = coalesce(excluded.pid, annotation.pid)",
            )?;
            let mut star = tx.prepare_cached(
                "INSERT INTO annotation (user, item, kind, pid, starred, starred_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT (user, item, kind) DO UPDATE SET pid = coalesce(excluded.pid, annotation.pid),
                       starred = excluded.starred,
                       starred_at = CASE WHEN excluded.starred = 0 THEN NULL WHEN annotation.starred = 1 THEN annotation.starred_at ELSE excluded.starred_at END",
            )?;
            let mut rate = tx.prepare_cached(
                "INSERT INTO annotation (user, item, kind, pid, rating) VALUES (?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT (user, item, kind) DO UPDATE SET rating = excluded.rating, pid = coalesce(excluded.pid, annotation.pid)",
            )?;
            let mut keep = tx.prepare_cached(
                "INSERT INTO imported (account, source, server_user, kind, item, server_item, pid, plays, played, starred, rating, at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                     ON CONFLICT (account, source, server_user, kind, item) DO UPDATE SET server_item = excluded.server_item,
                       pid = coalesce(excluded.pid, imported.pid), plays = excluded.plays, played = excluded.played,
                       starred = excluded.starred, rating = excluded.rating, at = excluded.at",
            )?;
            let at = now();
            for c in changes {
                let kind = c.kind;
                if c.add_plays > 0 || c.played.is_some() {
                    plays.execute(params![user.as_str(), c.item, crate::app::listening_data::kind_as_str(kind), c.pid, c.add_plays, c.played])?;
                    if kind == Kind::Song {
                        let groups = c.album.iter().map(|a| (a, Kind::Album)).chain(c.artists.iter().map(|a| (a, Kind::Artist)));
                        for (item, k) in groups {
                            plays.execute(params![user.as_str(), item, crate::app::listening_data::kind_as_str(k), Option::<String>::None, c.add_plays, c.played])?;
                        }
                    }
                }
                if let Some((on, when)) = c.star {
                    star.execute(params![user.as_str(), c.item, crate::app::listening_data::kind_as_str(kind), c.pid, on, on.then(|| when.unwrap_or(at))])?;
                }
                if let Some(r) = c.rating {
                    rate.execute(params![user.as_str(), c.item, crate::app::listening_data::kind_as_str(kind), c.pid, r.min(5)])?;
                }
                let n = &c.now;
                keep.execute(params![
                    key.account.as_str(),
                    key.source,
                    key.server_user,
                    crate::app::listening_data::kind_as_str(kind),
                    c.item,
                    n.server_item,
                    c.pid,
                    n.plays,
                    n.played,
                    n.starred,
                    n.rating,
                    at
                ])?;
            }
        }
        Ok(())
    }

    #[expect(clippy::excessive_nesting, reason = "over the limit when it was set (decision 0117)")]
    fn undo_import(&self, key: ImportKey, groups: impl Fn(&str) -> Option<(String, Vec<String>)>) -> Result<Undone> {
        // SE1: what is undone is what its transaction deletes. The rows are read, their songs' albums and artists asked of the
        // library (`groups`, outside the writer), and the rows read again inside the transaction: an import of the key that
        // landed in between is gone over again with them (at most three times), so no row is forgotten without its plays,
        // stars and ratings taken back.
        let user = key.account;
        for _ in 0..3 {
            let rows = annotations::imported_rows(&*self.reader()?, key)?;
            let song = crate::app::listening_data::kind_as_str(Kind::Song);
            let of: std::collections::HashMap<&str, (String, Vec<String>)> =
                rows.iter().filter(|r| r.0 == song && r.2 > 0).filter_map(|r| groups(&r.1).map(|g| (r.1.as_str(), g))).collect();
            let mut done = Undone { items: rows.len(), ..Undone::default() };
            let undone = self.userdata_file().write_blocking(|tx| {
                // SE2: listening's imported and annotation written here, made as listening; `groups` asks the library as its caller.
                let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
                if annotations::imported_rows(tx, key)? != rows {
                    return Ok(None);
                }
                {
                    let mut less = tx.prepare_cached(
                        "UPDATE annotation SET play_count = max(0, play_count - ?4), own_count = max(0, own_count - ?4) WHERE user = ?1 AND item = ?2 AND kind = ?3",
                    )?;
                    let mut unstar = tx.prepare_cached("UPDATE annotation SET starred = 0, starred_at = NULL WHERE user = ?1 AND item = ?2 AND kind = ?3 AND starred = 1")?;
                    let mut unrate = tx.prepare_cached("UPDATE annotation SET rating = 0 WHERE user = ?1 AND item = ?2 AND kind = ?3 AND rating = ?4")?;
                    for (kind, item, plays, starred, rating) in &rows {
                        if *plays > 0 {
                            less.execute(params![user.as_str(), item, kind, plays])?;
                            done.plays += *plays as u64;
                            if let Some((album, artists)) = of.get(item.as_str()) {
                                less.execute(params![user.as_str(), album, crate::app::listening_data::kind_as_str(Kind::Album), plays])?;
                                for a in artists {
                                    less.execute(params![user.as_str(), a, crate::app::listening_data::kind_as_str(Kind::Artist), plays])?;
                                }
                            }
                        }
                        if *starred {
                            done.unstarred += unstar.execute(params![user.as_str(), item, kind])?;
                        }
                        if *rating > 0 {
                            done.unrated += unrate.execute(params![user.as_str(), item, kind, rating])?;
                        }
                    }
                    tx.execute("DELETE FROM imported WHERE account = ?1 AND source = ?2 AND server_user = ?3", params![key.account.as_str(), key.source, key.server_user])?;
                }
                Ok(Some(done))
            })?;
            if let Some(done) = undone {
                return Ok(done);
            }
        }
        Err(anyhow::anyhow!("the import from {} kept changing while it was being undone: try again", key.source))
    }
}

impl UserDataScrobbles for UserData {
    fn set_scrobble_target(&self, tx: &UserdataTx, user: &AccountId, target: &str, name: &str, secret: &str) -> Result<()> {
        // SE2: listening's scrobble_queue, scrobble_target written here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        // SE1: the target and its queue told, in one transaction.
        tx.execute(
            "INSERT INTO scrobble_target (user, target, name, secret, broken, at) VALUES (?1, ?2, ?3, ?4, NULL, ?5)
                 ON CONFLICT (user, target) DO UPDATE SET name = excluded.name, secret = excluded.secret, broken = NULL, at = excluded.at",
            params![user.as_str(), target, name, secret, now()],
        )?;
        // What waited while it was stopped goes now.
        tx.execute("UPDATE scrobble_queue SET next = 0, tries = 0 WHERE user = ?1 AND target = ?2", params![user.as_str(), target])?;
        Ok(())
    }

    fn set_scrobble_on(&self, tx: &UserdataTx, user: &AccountId, target: &str, on: bool) -> Result<bool> {
        // SE2: listening's scrobble_queue, scrobble_target written here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        // SE1: the target and its queue told, in one transaction.
        let n = tx.execute("UPDATE scrobble_target SET off = ?3 WHERE user = ?1 AND target = ?2", params![user.as_str(), target, i64::from(!on)])?;
        if on {
            tx.execute("UPDATE scrobble_queue SET next = 0, tries = 0 WHERE user = ?1 AND target = ?2", params![user.as_str(), target])?;
        }
        Ok(n > 0)
    }

    fn forget_scrobble_target(&self, tx: &UserdataTx, user: &AccountId, target: &str) -> Result<()> {
        // SE2: listening's scrobble_queue, scrobble_target written here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        // SE1: it and its waiting plays, in one transaction.
        tx.execute("DELETE FROM scrobble_target WHERE user = ?1 AND target = ?2", params![user.as_str(), target])?;
        tx.execute("DELETE FROM scrobble_queue WHERE user = ?1 AND target = ?2", params![user.as_str(), target])?;
        Ok(())
    }

    fn scrobble_targets(&self, user: &AccountId) -> Result<Vec<parts_scrobbles::ScrobbleTarget>> {
        // SE2: listening's scrobble_queue, scrobble_target read here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(
            "SELECT t.target, t.name, t.broken, t.off,
                    (SELECT count(*) FROM scrobble_queue q WHERE q.user = t.user AND q.target = t.target),
                    (SELECT why FROM scrobble_queue q WHERE q.user = t.user AND q.target = t.target AND q.why IS NOT NULL ORDER BY q.at LIMIT 1)
             FROM scrobble_target t WHERE t.user = ?1 ORDER BY t.target",
        )?;
        let rows = st.query_map([user.as_str()], |r| {
            let kept: String = r.get(0)?;
            Ok((kept, r.get(1)?, r.get(2)?, r.get::<_, i64>(3)? == 0, r.get::<_, i64>(4)?.max(0) as u64, r.get(5)?))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (kept, name, broken, on, queued, waiting) = row?;
            // A service Cratarr does not know is no row Connections can show: said in the log, and left out.
            let Some(target) = parts_scrobbles::ScrobbleService::of(&kept) else {
                tracing::warn!(target: "scrobble", "a listening service Cratarr does not know: {kept}");
                continue;
            };
            out.push(parts_scrobbles::ScrobbleTarget { target, name, broken, on, queued, waiting });
        }
        Ok(out)
    }

    fn scrobble_secret(&self, user: &AccountId, target: &str) -> Result<Option<String>> {
        // SE2: listening's scrobble_target read here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        Ok(self
            .reader()?
            .query_row("SELECT secret FROM scrobble_target WHERE user = ?1 AND target = ?2 AND broken IS NULL AND off = 0", params![user.as_str(), target], |r| r.get(0))
            .optional()?)
    }

    fn scrobble_secret_any(&self, user: &AccountId, target: &str) -> Result<Option<String>> {
        // SE2: listening's scrobble_target read here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        Ok(self.reader()?.query_row("SELECT secret FROM scrobble_target WHERE user = ?1 AND target = ?2", params![user.as_str(), target], |r| r.get(0)).optional()?)
    }

    fn due_scrobbles(&self, now: i64, limit: usize) -> Result<Vec<parts_scrobbles::Queued>> {
        // SE2: listening's scrobble_queue, scrobble_target read here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(
            "SELECT q.id, q.user, q.target, q.song, q.at, q.tries, q.named FROM scrobble_queue q
             JOIN scrobble_target t ON t.user = q.user AND t.target = q.target AND t.broken IS NULL AND t.off = 0
             WHERE q.next <= ?1 ORDER BY q.at LIMIT ?2",
        )?;
        let rows = st.query_map(params![now, limit as i64], |r| {
            Ok(parts_scrobbles::Queued { id: r.get(0)?, user: AccountId::from_raw(r.get::<_, String>(1)?), target: r.get(2)?, song: r.get(3)?, at: r.get(4)?, tries: r.get(5)?, named: r.get(6)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn scrobbled(&self, tx: &UserdataTx, ids: &[i64]) -> Result<()> {
        // SE2: listening's scrobble_queue written here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        {
            let mut st = tx.prepare_cached("DELETE FROM scrobble_queue WHERE id = ?1")?;
            for id in ids {
                st.execute([id])?;
            }
        }
        Ok(())
    }

    fn scrobbles_wait(&self, tx: &UserdataTx, ids: &[i64], next: i64, why: &str) -> Result<()> {
        // SE2: listening's scrobble_queue written here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        {
            let mut st = tx.prepare_cached("UPDATE scrobble_queue SET tries = tries + 1, next = ?2, why = ?3 WHERE id = ?1")?;
            for id in ids {
                st.execute(params![id, next, why])?;
            }
        }
        Ok(())
    }

    fn scrobble_broken(&self, tx: &UserdataTx, user: &AccountId, target: &str, why: &str) -> Result<()> {
        // SE2: listening's scrobble_target written here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        tx.execute("UPDATE scrobble_target SET broken = ?3 WHERE user = ?1 AND target = ?2", params![user.as_str(), target, why])?;
        Ok(())
    }

    fn forget_scrobbles(&self, tx: &UserdataTx, user: &AccountId) -> Result<usize> {
        // SE2: listening's scrobble_queue written here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        Ok(tx.execute("DELETE FROM scrobble_queue WHERE user = ?1", [user.as_str()])?)
    }

    fn scrobble_way(&self, user: &AccountId) -> Result<userdata_scrobbles::Way> {
        let device: bool = self.reader()?.query_row(&format!("SELECT {FROM_DEVICE}"), [user.as_str()], |r| r.get(0))?;
        Ok(if device { userdata_scrobbles::Way::Device } else { userdata_scrobbles::Way::Server })
    }

    fn hand_over(&self, tx: &UserdataTx, user: &AccountId, plays: &[userdata_scrobbles::Named], now: i64) -> Result<userdata_scrobbles::Handed> {
        // SE2: listening's scrobble_queue, scrobble_seen written and scrobble_target read here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let mut handed = userdata_scrobbles::Handed::default();
        {
            let mut seen = tx.prepare_cached("INSERT OR IGNORE INTO scrobble_seen (user, id, at) VALUES (?1, ?2, ?3)")?;
            let mut queue = tx.prepare_cached(
                "INSERT INTO scrobble_queue (user, target, song, at, named)
                     SELECT ?1, target, '', ?2, ?3 FROM scrobble_target
                     WHERE user = ?1 AND broken IS NULL AND off = 0 AND (target != 'lastfm' OR ?2 >= ?4)",
            )?;
            for p in plays {
                if p.id.trim().is_empty() || p.artist.trim().is_empty() || p.title.trim().is_empty() || p.at > now + userdata_scrobbles::AHEAD_SECS {
                    handed.refused += 1;
                    continue;
                }
                if seen.execute(params![user.as_str(), p.id, now])? == 0 {
                    handed.again += 1;
                    continue;
                }
                queue.execute(params![user.as_str(), p.at, serde_json::to_string(p)?, now - userdata_scrobbles::LASTFM_LATEST_SECS])?;
                handed.queued += 1;
            }
        }
        Ok(handed)
    }

    fn keys_sent(&self, tx: &UserdataTx) -> Result<Vec<(String, String)>> {
        // SE2: listening's scrobble_target written and scrobble_queue read here, made as listening.
        let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
        let gone: Vec<(String, String)> = {
            let mut st = tx.prepare(
                "SELECT t.user, t.target FROM scrobble_target t
                     WHERE NOT EXISTS (SELECT 1 FROM scrobble_queue q WHERE q.user = t.user AND q.target = t.target)",
            )?;
            let all = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
            let mut device = tx.prepare(&format!("SELECT {FROM_DEVICE}"))?;
            let mut out = Vec::new();
            for (user, target) in all {
                if device.query_row([&user], |r| r.get::<_, bool>(0))? {
                    out.push((user, target));
                }
            }
            out
        };
        for (user, target) in &gone {
            tx.execute("DELETE FROM scrobble_target WHERE user = ?1 AND target = ?2", params![user, target])?;
        }
        Ok(gone)
    }
}

#[cfg(any(test, feature = "test-utils"))]
mod tests;

/// Test support of the trait's sources, beside their tests: as each source named its own.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    pub use super::tests::userdata_testing::*;
}
