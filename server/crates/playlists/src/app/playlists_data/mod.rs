//! Playlists's methods on the user data, as an extension trait the move made.

pub mod playlists;
use cratarr_core::db::file::UserdataTx;
use cratarr_domain::ids::{AccountId, PlaylistKey};
use std::collections::HashMap;

use anyhow::Result;
use rusqlite::{OptionalExtension, params};

use cratarr_store::userdata::UserData;

// SE2: the change log is the served's, in its library crate.
#[cfg(test)]
use cratarr_index::change_log::Since;
use cratarr_index::change_log::{ChangeKind, Op, log};
use cratarr_index::change_log;
use cratarr_domain::ids::PlaylistId;
use std::collections::HashSet;
use cratarr_store::userdata::now;
use cratarr_store::userdata::now_ms;
use cratarr_domain::playlist_ops::Entries;
use crate::app::playlists_data::playlists::COLUMNS;

/// What playlists asks of the user data.
pub trait PlaylistsData {
    /// Which of `account`'s playlist operations were applied (`None`) or refused (why), by their ids.
    fn ops_applied(&self, account: &AccountId, ops: &[String]) -> Result<HashMap<String, Option<String>>>;

    /// A shared playlist (by its key) of `owner` (none: purged) gone from the sight of `others`, the accounts other than its
    /// owner: each is told it as deleted (decision 0087).
    fn playlist_gone_for(&self, tx: &UserdataTx, key: &PlaylistKey, owner: Option<&AccountId>, others: &[String]) -> Result<()>;

    /// What `user` excluded everywhere changed: `tracks` or `artists`.
    fn excluded_changed(&self, tx: &UserdataTx, user: &AccountId, what: &str) -> Result<()>;

    /// One owner's playlists ('' the first administrator's), with their lines.
    fn playlists(&self, owner: &AccountId) -> Result<Vec<(playlists::Playlist, Vec<String>)>>;

    /// The owners who have playlists, the first administrator ('') among them when they do.
    fn playlist_owners(&self) -> Result<Vec<AccountId>>;

    /// A playlist by its id, while it is there.
    fn playlist_by_id(&self, id: &PlaylistId) -> Result<Option<playlists::Playlist>>;

    /// A playlist by its id, there or set aside (its name now, for what the sync keeps by its id).
    fn playlist_kept(&self, id: &PlaylistId) -> Result<Option<playlists::Playlist>>;

    /// The id of the owner's playlist of that name: the one there now, else the last one of that name set aside.
    fn playlist_id(&self, owner: &AccountId, name: &str) -> Result<Option<PlaylistId>>;

    /// The id a key 0.15 knew a playlist by leads to (`playlist_moved`).
    fn moved_playlist(&self, old: &str) -> Result<Option<String>>;

    /// Every key 0.15 knew a playlist by and the id it leads to: for what a page kept of them.
    fn playlists_moved(&self) -> Result<HashMap<String, String>>;

    /// The owner's playlist of that name and its lines.
    fn playlist(&self, owner: &AccountId, name: &str) -> Result<Option<(playlists::Playlist, Vec<String>)>>;

    /// The tracks of a playlist's entries there now, in order (decision 0101 point 11; none for one whose line never
    /// named a track's file).
    fn playlist_tracks(&self, owner: &AccountId, name: &str) -> Result<Option<Vec<Option<String>>>>;

    /// A playlist's entries by their ids (decision 0087), and when each one there came (epoch s; none for one held
    /// before the dates were kept), in order.
    fn playlist_entries(&self, owner: &AccountId, name: &str) -> Result<Option<(Entries, Vec<Option<i64>>)>>;

    /// The playlist's lines become `lines` (their tracks `tracks`), only while it holds `expected` (`None`: whatever it
    /// holds).
    fn write_playlist(&self, tx: &UserdataTx, owner: &AccountId, name: &str, expected: Option<&[String]>, lines: &[String], tracks: &playlists::Tracks) -> Result<playlists::Written>;

    /// The playlist's entries become `e` (its operations applied, decision 0087), only while it holds `expected`; the
    /// operations' ids kept (`account`'s) and, for one refused, why: one sent again is not applied again, and a refused
    /// one is refused again.
    #[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
    fn write_playlist_entries(
        &self,
        tx: &UserdataTx,
        owner: &AccountId,
        name: &str,
        expected: &[String],
        e: &Entries,
        account: &AccountId,
        ops: &[(String, Option<String>)],
        tracks: &playlists::Tracks,
    ) -> Result<playlists::Written>;

    /// A new playlist of the owner's holding `lines` (their tracks `tracks`): its id; none when another has the name
    /// (whatever the case).
    fn create_playlist(&self, tx: &UserdataTx, owner: &AccountId, name: &str, lines: &[String], tracks: &playlists::Tracks) -> Result<Option<String>>;

    /// The Music folder's `.m3u` files brought in, once: each owner's playlists by name, with their lines and when their
    /// file last changed (epoch s), which is when each was made and last changed here. One whose name another of the
    /// owner's has, whatever the case, is left out. Returns how many playlists came; none when they were brought in
    /// already.
    fn import_playlists(&self, tx: &UserdataTx, found: &[(String, String, Vec<String>, i64)], tracks: &playlists::Tracks) -> Result<usize>;

    /// The owner's playlist `from` named `to` (a rename keeps everything else).
    fn rename_playlist(&self, tx: &UserdataTx, owner: &AccountId, from: &str, to: &str) -> Result<playlists::Named>;

    /// The owner's playlist set aside (its Undo brings it back): the lines it held, and whether it was shared; none
    /// when there is no such playlist.
    fn delete_playlist(&self, tx: &UserdataTx, owner: &AccountId, name: &str) -> Result<Option<(Vec<String>, bool)>>;

    /// The owner's playlist `id`, set aside, brought back: an Undo by its id (PK7); `Unknown` when it is not one of the owner's set
    /// aside, `Taken` when another has its name now.
    fn restore_playlist_id(&self, tx: &UserdataTx, owner: &AccountId, id: &PlaylistId) -> Result<(String, playlists::Named)>;

    /// The playlists their owners share with everyone (decision 0051), by their ids.
    fn shared_playlists(&self) -> Result<HashSet<String>>;

    /// Shares a playlist (by its id, there or set aside: unshared as it goes) or stops; whether that changed anything.
    /// Logged (decision 0087): shared, everyone sees it come; no longer, its owner sees it changed (the others are told it
    /// is gone: `playlist_gone_for`). A playlist deleted is not logged back.
    fn set_playlist_shared(&self, tx: &UserdataTx, key: &PlaylistKey, on: bool) -> Result<bool>;

    /// Whether a playlist (by its key) is shared, or went shared.
    fn is_playlist_shared(&self, key: &PlaylistKey) -> Result<bool>;

    /// Whose a playlist is (by its key): an account's name, '' the first administrator's.
    fn playlist_owner(&self, key: &PlaylistKey) -> Result<Option<AccountId>>;

    /// A playlist came (`Op::Changed`: made, renamed, brought back) or went (deleted), by its id; `shared`: others saw
    /// it.
    fn playlist_changed(&self, tx: &UserdataTx, key: &PlaylistKey, op: Op, shared: bool) -> Result<()>;

    /// Whether the `.m3u` files were brought in already.
    fn playlists_imported(&self) -> Result<bool>;

    /// The owner's entries there now that have a track, by playlist: (playlist name, entry, line, track). What the
    /// minute pass looks at where a line's file went (`relink_playlists`).
    fn tracked_entries(&self, owner: &AccountId) -> Result<Vec<(String, String, String, String)>>;

    /// The owner's entries there now without a track, by playlist: (playlist name, entry, line). What the minute pass
    /// gives a track once the catalogue knows its line's file (one written before the catalogue read it, at the
    /// import of a library not read yet).
    fn untracked_entries(&self, owner: &AccountId) -> Result<Vec<(String, String, String)>>;

    /// Entries given the tracks their lines name now (`found`: playlist name, entry, track). Their lines stay as they
    /// are, so nothing about the playlist changes for anyone.
    fn give_tracks(&self, tx: &UserdataTx, owner: &AccountId, found: &[(String, String, String)]) -> Result<usize>;

    /// Entries led to where their track's file is now (`relinks`: playlist name, entry, the new line), each playlist
    /// changed and logged once. Returns the names of the playlists changed, with their lines now.
    fn relink_playlists(&self, tx: &UserdataTx, owner: &AccountId, relinks: &[(String, String, String)]) -> Result<Vec<(String, Vec<String>)>>;
}

impl PlaylistsData for UserData {
    fn ops_applied(&self, account: &AccountId, ops: &[String]) -> Result<HashMap<String, Option<String>>> {
        // SE2: the playlists' playlist_op read here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT why FROM playlist_op WHERE account = ?1 AND op_id = ?2")?;
        let mut out = HashMap::new();
        for op in ops {
            if let Some(why) = st.query_row(params![account.as_str(), op], |r| r.get::<_, Option<String>>(0)).optional()? {
                out.insert(op.clone(), why);
            }
        }
        Ok(out)
    }

    fn playlist_gone_for(&self, tx: &UserdataTx, key: &PlaylistKey, owner: Option<&AccountId>, others: &[String]) -> Result<()> {
        // The owner as its caller read it, never from the playlists' table above (OWN-1, cut 18).
        change_log::gone_for(tx, owner, key.as_str(), others)
    }

    fn excluded_changed(&self, tx: &UserdataTx, user: &AccountId, what: &str) -> Result<()> {
        log(tx, user, ChangeKind::Excluded, what, Op::Changed, false)
    }

    fn playlists(&self, owner: &AccountId) -> Result<Vec<(playlists::Playlist, Vec<String>)>> {
        // SE2: the playlists' playlist read here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(&format!("SELECT {COLUMNS} FROM playlist WHERE owner = ?1 AND gone IS NULL"))?;
        let found: Vec<playlists::Playlist> = st.query_map([owner.as_str()], playlists::playlist_row)?.collect::<rusqlite::Result<_>>()?;
        found
            .into_iter()
            .map(|p| {
                let lines = playlists::lines_of(&db, &p.id)?;
                Ok((p, lines))
            })
            .collect()
    }

    fn playlist_owners(&self) -> Result<Vec<AccountId>> {
        // SE2: the playlists' playlist read here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT DISTINCT owner FROM playlist WHERE gone IS NULL ORDER BY owner")?;
        Ok(st.query_map([], |r| r.get::<_, String>(0).map(AccountId::from_raw))?.collect::<rusqlite::Result<_>>()?)
    }

    fn playlist_by_id(&self, id: &PlaylistId) -> Result<Option<playlists::Playlist>> {
        Ok(playlists::by_id(&*self.reader()?, id.as_str())?.filter(|(_, gone)| !gone).map(|(p, _)| p))
    }

    fn playlist_kept(&self, id: &PlaylistId) -> Result<Option<playlists::Playlist>> {
        Ok(playlists::by_id(&*self.reader()?, id.as_str())?.map(|(p, _)| p))
    }

    fn playlist_id(&self, owner: &AccountId, name: &str) -> Result<Option<PlaylistId>> {
        // SE2: the playlists' playlist read here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT id FROM playlist WHERE owner = ?1 AND name = ?2 ORDER BY gone IS NOT NULL, gone DESC LIMIT 1")?;
        Ok(st.query_row(params![owner.as_str(), name], |r| r.get::<_, String>(0)).optional()?.map(PlaylistId::from_raw))
    }

    fn moved_playlist(&self, old: &str) -> Result<Option<String>> {
        // SE2: the playlists' playlist_moved read here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        Ok(self.reader()?.prepare_cached("SELECT id FROM playlist_moved WHERE old = ?1")?.query_row([old], |r| r.get(0)).optional()?)
    }

    fn playlists_moved(&self) -> Result<HashMap<String, String>> {
        // SE2: the playlists' playlist_moved read here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT old, id FROM playlist_moved")?;
        Ok(st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    fn playlist(&self, owner: &AccountId, name: &str) -> Result<Option<(playlists::Playlist, Vec<String>)>> {
        let db = self.reader()?;
        let Some(p) = playlists::named(&db, owner, name)? else { return Ok(None) };
        let lines = playlists::lines_of(&db, &p.id)?;
        Ok(Some((p, lines)))
    }

    fn playlist_tracks(&self, owner: &AccountId, name: &str) -> Result<Option<Vec<Option<String>>>> {
        // SE2: the playlists' playlist_item read here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        let db = self.reader()?;
        let Some(p) = playlists::named(&db, owner, name)? else { return Ok(None) };
        let mut st = db.prepare_cached("SELECT track FROM playlist_item WHERE playlist = ?1 AND n IS NOT NULL ORDER BY n")?;
        let rows = st.query_map([&p.id], |r| r.get::<_, Option<String>>(0))?;
        Ok(Some(rows.collect::<rusqlite::Result<_>>()?))
    }

    fn playlist_entries(&self, owner: &AccountId, name: &str) -> Result<Option<(Entries, Vec<Option<i64>>)>> {
        let db = self.reader()?;
        let Some(p) = playlists::named(&db, owner, name)? else { return Ok(None) };
        let (e, kept) = playlists::entries_of(&db, &p.id)?;
        let dates = e.live.iter().map(|x| kept.added.get(&x.id).copied().flatten()).collect();
        Ok(Some((e, dates)))
    }

    fn write_playlist(&self, tx: &UserdataTx, owner: &AccountId, name: &str, expected: Option<&[String]>, lines: &[String], tracks: &playlists::Tracks) -> Result<playlists::Written> {
        let w = playlists::write(tx, owner, name, expected, lines, None, tracks)?;
        Ok(w)
    }

    fn write_playlist_entries(
        &self,
        tx: &UserdataTx,
        owner: &AccountId,
        name: &str,
        expected: &[String],
        e: &Entries,
        account: &AccountId,
        ops: &[(String, Option<String>)],
        tracks: &playlists::Tracks,
    ) -> Result<playlists::Written> {
        // SE2: the playlists' playlist_op written here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        let w = playlists::write(tx, owner, name, Some(expected), &e.lines(), Some(e), tracks)?;
        if matches!(w, playlists::Written::Done { .. }) {
            let mut st = tx.prepare_cached("INSERT OR IGNORE INTO playlist_op (account, op_id, at, why) VALUES (?1, ?2, ?3, ?4)")?;
            for (op, why) in ops {
                st.execute(params![account.as_str(), op, now_ms(), why])?;
            }
        }
        Ok(w)
    }

    fn create_playlist(&self, tx: &UserdataTx, owner: &AccountId, name: &str, lines: &[String], tracks: &playlists::Tracks) -> Result<Option<String>> {
        // SE2: the playlists' playlist written here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        if playlists::taken(tx, owner, name, None)? {
            return Ok(None);
        }
        let (id, at) = (playlists::new_id(), now());
        tx.execute(
            "INSERT INTO playlist (id, owner, name, shared, created, changed) VALUES (?1, ?2, ?3, 0, ?4, ?4)",
            params![id, owner.as_str(), name, at],
        )?;
        let mut e = Entries::default();
        e.matched(lines, now_ms(), crate::playlist_ops::new_id);
        playlists::keep(tx, &PlaylistId::from_raw(id.as_str()), &e, &playlists::Kept::default(), tracks, at)?;
        Ok(Some(id))
    }

    fn import_playlists(&self, tx: &UserdataTx, found: &[(String, String, Vec<String>, i64)], tracks: &playlists::Tracks) -> Result<usize> {
        // SE2: the playlists' playlist, playlist_import, playlist_moved written here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        // SE1 by type: the whole import in one transaction.
        if tx.prepare_cached("SELECT 1 FROM playlist_import")?.exists([])? {
            return Ok(0);
        }
        let mut came = 0;
        for (account, wanted, lines, stamp) in found {
            let owner = AccountId::from_raw(account.clone()) /* I2: store next */;
            if playlists::taken(tx, &owner, wanted, None)? {
                tracing::warn!("playlist {wanted} of {account:?}: another has its name but for the case; left out");
                continue;
            }
            let id = playlists::new_id();
            tx.execute(
                "INSERT INTO playlist (id, owner, name, shared, created, changed) VALUES (?1, ?2, ?3, 0, ?4, ?4)",
                params![id, account, wanted, stamp],
            )?;
            let mut e = Entries::default();
            e.matched(lines, now_ms(), crate::playlist_ops::new_id);
            // A file does not say when each of its lines came.
            let added = e.live.iter().map(|x| (x.id.clone(), None)).collect();
            playlists::keep(tx, &PlaylistId::from_raw(id.as_str()), &e, &playlists::Kept { added, tracks: HashMap::new() }, tracks, now())?;
            // The name it goes by in its file leads to it.
            tx.execute("INSERT OR REPLACE INTO playlist_moved (old, id) VALUES (?1, ?2)", params![playlists::old_key(&owner, wanted), id])?;
            // A change like any other (decision 0087): a device that has read the log reads what came.
            playlists::log_playlist(tx, &id, Op::Changed, false)?;
            came += 1;
        }
        tx.execute("INSERT INTO playlist_import (one, at, found) VALUES (1, ?1, ?2)", params![now(), came as i64])?;
        Ok(came)
    }

    fn rename_playlist(&self, tx: &UserdataTx, owner: &AccountId, from: &str, to: &str) -> Result<playlists::Named> {
        // SE2: the playlists' playlist written here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        let Some(p) = playlists::named(tx, owner, from)? else { return Ok(playlists::Named::Unknown) };
        if playlists::taken(tx, owner, to, Some(&p.id))? {
            return Ok(playlists::Named::Taken);
        }
        tx.execute("UPDATE playlist SET name = ?2, changed = ?3 WHERE id = ?1", params![p.id, to, now()])?;
        let lines = playlists::lines_of(tx, &p.id)?;
        Ok(playlists::Named::Done(lines))
    }

    fn delete_playlist(&self, tx: &UserdataTx, owner: &AccountId, name: &str) -> Result<Option<(Vec<String>, bool)>> {
        // SE2: the playlists' playlist written here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        let Some(p) = playlists::named(tx, owner, name)? else { return Ok(None) };
        tx.execute("UPDATE playlist SET gone = ?2 WHERE id = ?1", params![p.id, now_ms()])?;
        let lines = playlists::lines_of(tx, &p.id)?;
        Ok(Some((lines, p.shared)))
    }

    fn restore_playlist_id(&self, tx: &UserdataTx, owner: &AccountId, id: &PlaylistId) -> Result<(String, playlists::Named)> {
        let id = id.as_str();
        // SE2: the playlists' playlist written here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        let Some((p, gone)) = playlists::by_id(tx, id)? else { return Ok((String::new(), playlists::Named::Unknown)) };
        if !gone || p.owner != AccountId::from_raw(owner.as_str()) /* I2: store next */ {
            return Ok((p.name, playlists::Named::Unknown));
        }
        if playlists::taken(tx, owner, &p.name, None)? {
            return Ok((p.name, playlists::Named::Taken));
        }
        tx.execute("UPDATE playlist SET gone = NULL, changed = ?2 WHERE id = ?1", params![id, now()])?;
        let lines = playlists::lines_of(tx, id)?;
        Ok((p.name, playlists::Named::Done(lines)))
    }

    fn shared_playlists(&self) -> Result<HashSet<String>> {
        // SE2: the playlists' playlist read here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT id FROM playlist WHERE shared = 1 AND gone IS NULL")?;
        Ok(st.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<_>>()?)
    }

    fn set_playlist_shared(&self, tx: &UserdataTx, key: &PlaylistKey, on: bool) -> Result<bool> {
        let id = key.as_str();
        // SE2: the playlists' playlist written here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        // SE1: the change and its log entry together, in one transaction.
        let n = tx.execute("UPDATE playlist SET shared = ?2 WHERE id = ?1 AND shared <> ?2", params![id, on])?;
        let deleted = tx
            .prepare_cached("SELECT 1 FROM change_log WHERE kind = 'playlist' AND item = ?1 AND op = 'deleted' AND seen_by = ''")?
            .exists([id])?;
        if n > 0 && !deleted {
            playlists::log_playlist(tx, id, Op::Changed, on)?;
        }
        Ok(n > 0)
    }

    fn is_playlist_shared(&self, key: &PlaylistKey) -> Result<bool> {
        Ok(playlists::by_id(&*self.reader()?, key.as_str())?.is_some_and(|(p, _)| p.shared))
    }

    fn playlist_owner(&self, key: &PlaylistKey) -> Result<Option<AccountId>> {
        playlists::owner_of(&*self.reader()?, key.as_str())
    }

    fn playlist_changed(&self, tx: &UserdataTx, key: &PlaylistKey, op: Op, shared: bool) -> Result<()> {
        playlists::log_playlist(tx, key.as_str(), op, shared)
    }

    fn playlists_imported(&self) -> Result<bool> {
        // SE2: the playlists' playlist_import read here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        Ok(self.reader()?.prepare_cached("SELECT 1 FROM playlist_import")?.exists([])?)
    }

    fn tracked_entries(&self, owner: &AccountId) -> Result<Vec<(String, String, String, String)>> {
        // SE2: the playlists' playlist_item read here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(
            "SELECT p.name, i.entry, i.line, i.track FROM playlist_item i JOIN playlist p ON p.id = i.playlist
             WHERE p.owner = ?1 AND p.gone IS NULL AND i.n IS NOT NULL AND i.track IS NOT NULL",
        )?;
        let rows = st.query_map([owner.as_str()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn untracked_entries(&self, owner: &AccountId) -> Result<Vec<(String, String, String)>> {
        // SE2: the playlists' playlist_item read here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(
            "SELECT p.name, i.entry, i.line FROM playlist_item i JOIN playlist p ON p.id = i.playlist
             WHERE p.owner = ?1 AND p.gone IS NULL AND i.n IS NOT NULL AND i.track IS NULL",
        )?;
        let rows = st.query_map([owner.as_str()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn give_tracks(&self, tx: &UserdataTx, owner: &AccountId, found: &[(String, String, String)]) -> Result<usize> {
        // SE2: the playlists' playlist_item written here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        let mut n = 0;
        for (name, entry, track) in found {
            let Some(p) = playlists::named(tx, owner, name)? else { continue };
            n += tx.execute("UPDATE playlist_item SET track = ?3 WHERE playlist = ?1 AND entry = ?2 AND track IS NULL", params![p.id, entry, track])?;
        }
        Ok(n)
    }

    fn relink_playlists(&self, tx: &UserdataTx, owner: &AccountId, relinks: &[(String, String, String)]) -> Result<Vec<(String, Vec<String>)>> {
        // SE2: the playlists' playlist, playlist_item written here, made as the playlists.
        let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
        let mut changed: Vec<String> = Vec::new();
        for (name, entry, line) in relinks {
            let Some(p) = playlists::named(tx, owner, name)? else { continue };
            let n = tx.execute("UPDATE playlist_item SET line = ?3 WHERE playlist = ?1 AND entry = ?2 AND n IS NOT NULL", params![p.id, entry, line])?;
            if n > 0 && !changed.contains(&p.id) {
                tx.execute("UPDATE playlist SET changed = ?2 WHERE id = ?1", params![p.id, now()])?;
                playlists::log_playlist(tx, &p.id, Op::Changed, false)?;
                changed.push(p.id.clone());
            }
        }
        let mut out = Vec::new();
        for id in changed {
            let name: String = tx.query_row("SELECT name FROM playlist WHERE id = ?1", [&id], |r| r.get(0))?;
            out.push((name, playlists::lines_of(tx, &id)?));
        }
        Ok(out)
    }
}

#[cfg(any(test, feature = "test-utils"))]
mod tests;

/// Test support of the trait's sources, beside their tests: as each source named its own.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    pub use super::tests::playlists_testing::*;
}
