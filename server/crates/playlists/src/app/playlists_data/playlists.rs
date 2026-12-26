//! What the trait's methods from `store`'s `userdata::playlists` read of their own file, as it held it.

use cratarr_domain::ids::{AccountId, PlaylistId};
use std::collections::HashMap;

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use cratarr_index::change_log::{ChangeKind, Op, log};
use cratarr_store::userdata::{now, now_ms};
use cratarr_domain::{playlist_ops::Entries, playlist_ops::Entry, playlist_ops::Gone};

/// A playlist as kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playlist {
    pub id: String,
    pub owner: AccountId,
    pub name: String,
    pub shared: bool,
    /// Epoch seconds.
    pub created: i64,
    pub changed: i64,
}

/// The key 0.15 knew a playlist by: its name in the first administrator's playlists, `owner/name` in another's.
pub fn old_key(owner: &AccountId, name: &str) -> String {
    if owner.as_str().is_empty() /* I2: '' = the first administrator */ { name.to_string() } else { format!("{owner}/{name}") }
}

/// A playlist's id: `pl-` and 12 hex digits from the system's random source.
pub fn new_id() -> String {
    format!("pl-{}", cratarr_core::random::random_hex(6))
}

/// What a write found.
#[derive(Debug, PartialEq, Eq)]
pub enum Written {
    /// No such playlist.
    Unknown,
    /// It no longer held what the write expected: nothing was written.
    Stale,
    /// Written (or already so): the lines it held before.
    Done { before: Vec<String> },
}

/// What a rename or a playlist brought back found.
#[derive(Debug, PartialEq, Eq)]
pub enum Named {
    Unknown,
    /// Another of the owner's playlists has the name (whatever the case).
    Taken,
    /// Done: the playlist's lines.
    Done(Vec<String>),
}

pub(super) const COLUMNS: &str = "id, owner, name, shared, created, changed";

pub(super) fn playlist_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Playlist> {
    Ok(Playlist { id: r.get(0)?, owner: AccountId::from_raw(r.get::<_, String>(1)?), name: r.get(2)?, shared: r.get::<_, i64>(3)? != 0, created: r.get(4)?, changed: r.get(5)? })
}

/// A playlist by its id, there now or set aside.
pub(super) fn by_id(conn: &Connection, id: &str) -> Result<Option<(Playlist, bool)>> {
    // SE2: the playlists' playlist read here, made as the playlists.
    let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
    let mut st = conn.prepare_cached(&format!("SELECT {COLUMNS}, gone IS NOT NULL FROM playlist WHERE id = ?1"))?;
    Ok(st.query_row([id], |r| Ok((playlist_row(r)?, r.get::<_, bool>(6)?))).optional()?)
}

/// The owner's playlist of that name, there now.
pub(super) fn named(conn: &Connection, owner: &AccountId, name: &str) -> Result<Option<Playlist>> {
    // SE2: the playlists' playlist read here, made as the playlists.
    let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
    let mut st = conn.prepare_cached(&format!("SELECT {COLUMNS} FROM playlist WHERE owner = ?1 AND name = ?2 AND gone IS NULL"))?;
    Ok(st.query_row(params![owner.as_str(), name], playlist_row).optional()?)
}

/// Whether another of the owner's playlists (not `except`) has `name`, whatever the case.
pub fn taken(conn: &Connection, owner: &AccountId, name: &str, except: Option<&str>) -> Result<bool> {
    // SE2: the playlists' playlist read here, made as the playlists.
    let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
    let mut st = conn.prepare_cached("SELECT id, name FROM playlist WHERE owner = ?1 AND gone IS NULL")?;
    let wanted = name.to_lowercase();
    let rows = st.query_map([owner.as_str()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    for row in rows {
        let (id, n) = row?;
        if Some(id.as_str()) != except && n.to_lowercase() == wanted {
            return Ok(true);
        }
    }
    Ok(false)
}

/// A playlist's lines in order.
pub(super) fn lines_of(conn: &Connection, id: &str) -> Result<Vec<String>> {
    // SE2: the playlists' playlist_item read here, made as the playlists.
    let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
    let mut st = conn.prepare_cached("SELECT line FROM playlist_item WHERE playlist = ?1 AND n IS NOT NULL ORDER BY n")?;
    let rows = st.query_map([id], |r| r.get::<_, String>(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// What a playlist's rows keep beside its entries, by entry id: when each came, and its track.
#[derive(Default)]
pub struct Kept {
    pub added: HashMap<String, Option<i64>>,
    pub tracks: HashMap<String, Option<String>>,
}

/// The tracks lines name now (`Store`'s catalogue's answer), by line; a line not in it names none.
pub type Tracks = HashMap<String, Option<String>>;

/// A playlist's entries as kept, and when each came and its track.
pub(super) fn entries_of(conn: &Connection, id: &str) -> Result<(Entries, Kept)> {
    // SE2: the playlists' playlist_item read here, made as the playlists.
    let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
    let mut st = conn.prepare_cached("SELECT entry, n, line, added, placed, gone, after, track FROM playlist_item WHERE playlist = ?1")?;
    let rows = st.query_map([id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<i64>>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<i64>>(3)?,
            r.get::<_, i64>(4)?,
            r.get::<_, Option<i64>>(5)?,
            r.get::<_, Option<String>>(6)?,
            r.get::<_, Option<String>>(7)?,
        ))
    })?;
    let (mut live, mut e, mut kept) = (Vec::new(), Entries::default(), Kept::default());
    for row in rows {
        let (entry, n, line, came, placed, gone, after, track) = row?;
        kept.added.insert(entry.clone(), came);
        kept.tracks.insert(entry.clone(), track);
        match (n, gone) {
            (_, Some(at)) => {
                e.gone.insert(entry, Gone { line, after, at });
            }
            (Some(n), None) => {
                e.placed.insert(entry.clone(), placed);
                live.push((n, Entry { id: entry, line }));
            }
            (None, None) => {}
        }
    }
    live.sort_by_key(|(n, _)| *n);
    e.live = live.into_iter().map(|(_, x)| x).collect();
    Ok((e, kept))
}

/// A playlist's entries kept as `e` has them: its rows replaced. An entry new to it came now (`at`, epoch s), one it
/// kept keeps its date. Its track is the one its line names now (`tracks`), else the one it had (its file gone, it is
/// that track's still).
pub fn keep(tx: &Transaction<'_>, id: &PlaylistId, e: &Entries, kept: &Kept, tracks: &Tracks, at: i64) -> Result<()> {
    // SE2: the playlists' playlist_item written here, made as the playlists.
    let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
    let id = id.as_str();
    tx.execute("DELETE FROM playlist_item WHERE playlist = ?1", [id])?;
    let mut st = tx.prepare_cached(
        "INSERT INTO playlist_item (playlist, entry, n, line, track, added, placed, gone, after) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )?;
    let had = |entry: &str| kept.tracks.get(entry).cloned().flatten();
    for (n, x) in e.live.iter().enumerate() {
        let came = kept.added.get(&x.id).copied().unwrap_or(Some(at));
        let placed = e.placed.get(&x.id).copied().unwrap_or(0);
        let track = tracks.get(&x.line).cloned().flatten().or_else(|| had(&x.id));
        st.execute(params![id, x.id, n as i64, x.line, track, came, placed, Option::<i64>::None, Option::<String>::None])?;
    }
    for (entry, g) in &e.gone {
        let came = kept.added.get(entry).copied().flatten();
        st.execute(params![id, entry, Option::<i64>::None, g.line, had(entry), came, 0i64, g.at, g.after])?;
    }
    Ok(())
}

/// Whose a playlist is (by its id): an account's name, '' the first administrator's.
pub(super) fn owner_of(conn: &Connection, id: &str) -> Result<Option<AccountId>> {
    Ok(by_id(conn, id)?.map(|(p, _)| p.owner))
}

/// A playlist's change logged by its id (decision 0087), under its owner: seen by others while it is shared, or went
/// shared (`shared`: its sharing changed, so others see that).
pub(super) fn log_playlist(conn: &Connection, id: &str, op: Op, shared: bool) -> Result<()> {
    let Some((p, _)) = by_id(conn, id)? else { return Ok(()) };
    log(conn, &p.owner, ChangeKind::Playlist, id, op, shared || p.shared)
}

/// The lines of a playlist written into `tx`, its entries matched (or given: `given`), while it holds `expected`.
pub(super) fn write(
    tx: &Transaction<'_>,
    owner: &AccountId,
    name: &str,
    expected: Option<&[String]>,
    lines: &[String],
    given: Option<&Entries>,
    tracks: &Tracks,
) -> Result<Written> {
    // SE2: the playlists' playlist written here, made as the playlists.
    let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
    let Some(p) = named(tx, owner, name)? else { return Ok(Written::Unknown) };
    let (mut e, kept) = entries_of(tx, &p.id)?;
    let before = e.lines();
    if expected.is_some_and(|x| x != before.as_slice()) {
        return Ok(Written::Stale);
    }
    match given {
        Some(g) => e = g.clone(),
        None => e.matched(lines, now_ms(), crate::playlist_ops::new_id),
    }
    let at = now();
    keep(tx, &PlaylistId::from_raw(p.id.as_str()), &e, &kept, tracks, at)?;
    if e.lines() != before {
        tx.execute("UPDATE playlist SET changed = ?2 WHERE id = ?1", params![p.id, at])?;
        log_playlist(tx, &p.id, Op::Changed, false)?;
    }
    Ok(Written::Done { before })
}

/// Removed entries forgotten past their time (`cut`, epoch ms), and playlists set aside and operations applied by then.
pub fn forget_old(tx: &Transaction<'_>, cut_ms: i64) -> Result<usize> {
    // SE2: the playlists' playlist, playlist_item written here, made as the playlists.
    let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
    let mut n = tx.execute("DELETE FROM playlist_item WHERE gone < ?1", [cut_ms])?;
    n += tx.execute("DELETE FROM playlist_item WHERE playlist IN (SELECT id FROM playlist WHERE gone < ?1)", [cut_ms])?;
    n += tx.execute("DELETE FROM playlist WHERE gone < ?1", [cut_ms])?;
    n += tx.execute("DELETE FROM playlist_op WHERE at < ?1", [cut_ms])?;
    Ok(n)
}
