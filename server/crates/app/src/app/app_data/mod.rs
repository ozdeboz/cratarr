//! App's methods on the user data, as an extension trait the move made.

mod labels;
mod moved;
mod preferences;
use cratarr_core::db::file::UserdataTx;
use cratarr_domain::ids::AccountId;
use anyhow::Result;

use cratarr_store::userdata::UserData;
use cratarr_store::userdata::labels::Kept;
use cratarr_store::userdata::labels::LabelUserJoined;
use cratarr_crates::app::crates_data::labels::kept_in;
use rusqlite::params;
pub use cratarr_store::userdata::parts::annotations::Ended;
pub use cratarr_store::userdata::parts::annotations::Heard;
pub use cratarr_store::userdata::parts::annotations::Logged;
pub use cratarr_store::userdata::parts::annotations::Kind;
pub use cratarr_store::userdata::parts::annotations::Annotation;
pub use cratarr_store::userdata::parts::annotations::Imported;
pub use cratarr_store::userdata::parts::annotations::Undone;
pub use cratarr_store::userdata::parts::annotations::ImportKey;
pub use cratarr_store::userdata::parts::annotations::ImportChange;
pub use cratarr_store::userdata::parts::annotations::Review;
pub use cratarr_store::userdata::AppQueue;
pub use cratarr_store::userdata::Bookmark;
pub use cratarr_store::userdata::AnnotationRow;
pub use cratarr_store::userdata::UserJoined;
pub use cratarr_store::userdata::ExcludedArtist;
use cratarr_store::userdata::Followed;
use cratarr_store::userdata::ON_SONGS;
use cratarr_requests::app::requests_data::RequestsData;
use cratarr_index::change_log;
use cratarr_store::userdata::offline::KEEP_SECS;
#[cfg(test)]
use cratarr_index::change_log::ChangeKind;
#[cfg(test)]
use cratarr_index::change_log::Op;
#[cfg(test)]
// SE2: the change log is the served's, in its library crate.
use cratarr_index::change_log::Since;
/// `forget_old_offline` in `tx`: how many rows went.
fn forget_old_offline_in(tx: &rusqlite::Transaction<'_>, now: i64) -> Result<usize> {
    let cut = now - KEEP_SECS;
    let mut n = cratarr_listening::app::listening_data::forget_old_plays_seen(tx, cut)?;
    n += cratarr_store::userdata::offline::forget_kept_answers(tx, cut)?;
    n += cratarr_listening::app::listening_data::forget_old_scrobble_seen(tx, cut)?;
    n += cratarr_playlists::app::playlists_data::playlists::forget_old(tx, cut * 1000)?;
    n += change_log::prune(tx, cut * 1000)?;
    Ok(n)
}

/// What app asks of the user data.
pub trait AppData {
    /// A hand join of two labels in the user data (MATCH.8 (e), LBL.8 (c)): each account's heart and Out entry of `from` (`la-<n>`)
    /// are `into`'s, as the domain's `label::joined` says (the heart the union, its stamp the later; the Out entry where either was);
    /// `from` keeps none. One transaction. What it changed, for its Undo. Blocking.
    fn join_labels(&self, tx: &UserdataTx, from: &str, into: &str) -> Result<LabelUserJoined>;

    /// A label join's Undo in the user data (MATCH.8 (e), LBL.8 (c)): each account's heart and Out entry back on `from` as they were;
    /// `into`'s as before the join, but for what a later write changed there since, which stays. Blocking.
    fn unjoin_labels(&self, tx: &UserdataTx, joined: &LabelUserJoined) -> Result<()>;

    /// Every artist the user data names by their id for life (`ids::artists_named`), wherever `NAMING` looks: a favourite, plays
    /// or a rating, what an import brought, their words, a preference, a related artist (RT01b: never forgotten while it does).
    /// Blocking.
    fn artists_named(&self) -> Result<std::collections::BTreeSet<i64>>;

    /// Every label the user data names by its id for life (`ids::labels_named`), wherever `NAMING` looks: a heart, an Out entry, a
    /// preference, what changed when (LBL.9, T-DC3-33: a label is never forgotten while it does). Blocking.
    fn labels_named(&self) -> Result<std::collections::BTreeSet<i64>>;

    /// Everything keyed to a song follows its persistent key to its new song id (the catalogue was rebuilt; COU.9, T-COU-19): its
    /// annotations (plays, hearts, stars, ratings), what imports brought in, its bookmarks, its play history and the playlist lines on
    /// it. `moves` is (persistent key, song id now). A key two songs have moves no row to either: each such row is counted
    /// (T-COU-18). Ids are for life, so what lies on one of `songs`, the ids of tracks alive, listed or away with their library, stays.
    /// Where the new id has rows of its own, the old id's fold into them by each table's rule (`moved::follow_songs`, 0101).
    fn follow_pids(&self, tx: &UserdataTx, moves: &[(String, String)], songs: &std::collections::HashSet<String>) -> Result<Followed>;

    /// The rows on each song carry its persistent key now (T-COU-6): at every build, so a handover (Replace's take-over, a better
    /// copy, a track back) gives the rows on a track its key, and a fresh start finds them by it. `keys` is (persistent key, song id).
    /// How many rows took a new key.
    fn carry_pids(&self, tx: &UserdataTx, keys: &[(String, String)]) -> Result<usize>;

    /// Everything that names one of these tracks, (old, new), moves to the new one, in one transaction: a play or a
    /// favourite on the old id is on the new id after, and none is lost or counted twice. Rows moved by table, the tables
    /// with none left out. Blocking.
    fn move_tracks(&self, tx: &UserdataTx, moved: &[(i64, i64)]) -> Result<Vec<(&'static str, u64)>>;

    /// Forgets what is kept here past its time (as of `now`, epoch s): older than `KEEP_SECS`, and the change log
    /// past `LOG_MOST` rows, its floor raised to the last rev gone. Returns how many rows went.
    fn forget_old_offline(&self, tx: &UserdataTx, now: i64) -> Result<usize>;

    /// Whether anything kept here is past its time at `now`: what `forget_old_offline` would forget, worked out and let go of (its
    /// transaction rolled back). The runner's schedule asks it without a job (SCENARIOS-RN2 RN2.1: a round only where something is due).
    fn offline_past(&self, now: i64) -> Result<bool>;

    /// "Delete play history" (0.9.5): an account's plays and what was made of them: its log, its counts (its stars and
    /// ratings stay), the plays waiting to be sent, its last Discover look. How many plays went.
    fn forget_history(&self, tx: &UserdataTx, user: &AccountId) -> Result<usize>;

    /// A hand join of two artists in the user data (MATCH.8): every account's row of `from` (its heart, its plays and rating by
    /// artist, an OpenSubsonic star) is `into`'s, each account's two the union, its heart's time the later (0087); its Out entry
    /// `into`'s. In one transaction. What it changed, for its Undo. Blocking.
    fn join_artists(&self, tx: &UserdataTx, from: &str, into: &str) -> Result<UserJoined>;

    /// A join's Undo in the user data (MATCH.8 (c), (g)): `from`'s rows back as they were; `into`'s as before the join, but for what a
    /// later write changed there since, which stays (carol's heart on `into` after the join), field by field. Blocking.
    fn unjoin_artists(&self, tx: &UserdataTx, joined: &UserJoined) -> Result<()>;

    /// `move_filters`, in a transaction of its own. Blocking.
    fn move_filters(&self, tx: &UserdataTx, moved: &cratarr_store::moved::Moved) -> Result<cratarr_store::moved::Report>;
}

impl AppData for UserData {
    fn join_labels(&self, tx: &UserdataTx, from: &str, into: &str) -> Result<LabelUserJoined> {
        // SE2: the crates' tables read here, made as the crates.
        let _crates = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Crates>();
        let users: Vec<String> = tx
            .prepare(
                "SELECT user FROM annotation WHERE item = ?1 AND kind = 'label' AND starred = 1
                     UNION SELECT user FROM excluded_label WHERE label = ?1 ORDER BY 1",
            )?
            .query_map([from], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut joined = LabelUserJoined { from: from.to_string(), into: into.to_string(), accounts: Vec::new() };
        for user in users {
            let (f, i) = (kept_in(tx, &AccountId::from_raw(user.clone()) /* I2: store next */, from)?, kept_in(tx, &AccountId::from_raw(user.clone()) /* I2: store next */, into)?);
            let after = cratarr_domain::label::joined(f, i);
            labels::put_in(tx, &AccountId::from_raw(user.clone()) /* I2: store next */, into, after, i)?;
            labels::put_in(tx, &AccountId::from_raw(user.clone()) /* I2: store next */, from, Kept::default(), f)?;
            joined.accounts.push((AccountId::from_raw(user) /* I2: store next */, f, i, after));
        }
        Ok(joined)
    }

    fn unjoin_labels(&self, tx: &UserdataTx, joined: &LabelUserJoined) -> Result<()> {
        for (user, from, into, after) in &joined.accounts {
            labels::put_in(tx, &user, &joined.from, *from, kept_in(tx, &user, &joined.from)?)?;
            let now = kept_in(tx, &user, &joined.into)?;
            let stays = Kept { heart: if now.heart == after.heart { into.heart } else { now.heart }, out: if now.out == after.out { into.out } else { now.out } };
            labels::put_in(tx, &user, &joined.into, stays, now)?;
        }
        Ok(())
    }

    fn artists_named(&self) -> Result<std::collections::BTreeSet<i64>> {
        self.named_by("ar-", |text| cratarr_domain::ids::served::artists_named(text).collect())
    }

    fn labels_named(&self) -> Result<std::collections::BTreeSet<i64>> {
        self.named_by("la-", |text| cratarr_domain::ids::served::labels_named(text).collect())
    }

    fn follow_pids(&self, tx: &UserdataTx, moves: &[(String, String)], songs: &std::collections::HashSet<String>) -> Result<Followed> {
        let mut to: std::collections::HashMap<&str, Option<&str>> = std::collections::HashMap::new();
        for (pid, item) in moves {
            to.entry(pid.as_str()).and_modify(|now| *now = now.filter(|n| *n == item.as_str())).or_insert(Some(item.as_str()));
        }
        let mut apart = 0;
        // Where each old id goes, by the keys its rows carry: (old id, new id), once per table that names it.
        let mut found: Vec<(String, String)> = Vec::new();
        for (table, column, of_songs) in ON_SONGS {
            // SE2 (Q1): each table's rows as its owner's.
            let _owner = cratarr_core::db::owned::acting_for(table);
            let mut rows = tx.prepare_cached(&format!("SELECT DISTINCT pid, {column} FROM {table} WHERE pid IS NOT NULL AND {column} IS NOT NULL{of_songs}"))?;
            let rows: Vec<(String, String)> = rows.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
            for (pid, item) in rows.into_iter().filter(|(_, item)| !songs.contains(item)) {
                match to.get(pid.as_str()) {
                    Some(Some(now)) if *now != item.as_str() => found.push((item, now.to_string())),
                    Some(None) => apart += 1,
                    _ => {}
                }
            }
        }
        // An old id goes to the one new id its rows' keys name; named two ways, it goes to neither and is counted (T-COU-18).
        let mut to_new: std::collections::HashMap<&str, Option<&str>> = std::collections::HashMap::new();
        for (old, new) in &found {
            to_new.entry(old.as_str()).and_modify(|to| *to = to.filter(|t| *t == new.as_str())).or_insert(Some(new.as_str()));
        }
        apart += found.iter().filter(|(old, _)| to_new[old.as_str()].is_none()).count();
        let pairs: std::collections::HashMap<String, String> =
            to_new.into_iter().filter_map(|(old, new)| Some((old.to_string(), new?.to_string()))).collect();
        let moved = moved::follow_songs(tx, &pairs)? as usize;
        Ok(Followed { moved, apart })
    }

    fn carry_pids(&self, tx: &UserdataTx, keys: &[(String, String)]) -> Result<usize> {
        tx.execute_batch("CREATE TEMP TABLE IF NOT EXISTS song_keys (song TEXT PRIMARY KEY, pid TEXT NOT NULL) WITHOUT ROWID; DELETE FROM temp.song_keys;")?;
        {
            let mut put = tx.prepare_cached("INSERT OR REPLACE INTO temp.song_keys (song, pid) VALUES (?1, ?2)")?;
            for (pid, song) in keys {
                put.execute(params![song, pid])?;
            }
        }
        let mut n = 0;
        for (table, column, of_songs) in ON_SONGS {
            // SE2 (Q1): each table's rows as its owner's.
            let _owner = cratarr_core::db::owned::acting_for(table);
            n += tx.execute(
                &format!(
                    "UPDATE {table} SET pid = (SELECT k.pid FROM temp.song_keys k WHERE k.song = {table}.{column})
                          WHERE {column} IN (SELECT song FROM temp.song_keys){of_songs}
                            AND pid IS NOT (SELECT k.pid FROM temp.song_keys k WHERE k.song = {table}.{column})"
                ),
                [],
            )?;
        }
        tx.execute_batch("DELETE FROM temp.song_keys;")?;
        Ok(n)
    }

    fn move_tracks(&self, tx: &UserdataTx, moved: &[(i64, i64)]) -> Result<Vec<(&'static str, u64)>> {
        let counts = moved::move_tracks(tx, moved)?;
        Ok(counts)
    }

    fn forget_old_offline(&self, tx: &UserdataTx, now: i64) -> Result<usize> {
        let n = crate::app::app_data::forget_old_offline_in(tx, now)?;
        Ok(n)
    }

    fn offline_past(&self, now: i64) -> Result<bool> {
        // SE1 by type: the prune rehearsed, never kept.
        Ok(self.userdata_file().dry_run_blocking(|tx| crate::app::app_data::forget_old_offline_in(tx, now))? > 0)
    }

    fn forget_history(&self, tx: &UserdataTx, user: &AccountId) -> Result<usize> {
        let removed = cratarr_listening::app::listening_data::forget_plays(tx, user)?;
        cratarr_discover::discover_data::forget_looks(tx, user)?;
        Ok(removed)
    }

    fn join_artists(&self, tx: &UserdataTx, from: &str, into: &str) -> Result<UserJoined> {
        let annotations = cratarr_listening::app::listening_data::artist_joins::join_rows(tx, from, into)?;
        let outs = cratarr_crates::app::crates_data::artist_joins::join_outs(tx, from, into)?;
        Ok(UserJoined { from: from.to_string(), into: into.to_string(), annotations, outs })
    }

    fn unjoin_artists(&self, tx: &UserdataTx, joined: &UserJoined) -> Result<()> {
        cratarr_listening::app::listening_data::artist_joins::unjoin_rows(tx, &joined.from, &joined.into, &joined.annotations)?;
        cratarr_crates::app::crates_data::artist_joins::unjoin_outs(tx, &joined.from, &joined.into, &joined.outs)
    }

    fn move_filters(&self, tx: &UserdataTx, moved: &cratarr_store::moved::Moved) -> Result<cratarr_store::moved::Report> {
        let report = preferences::move_filters(tx, moved, cratarr_store::userdata::now_ms())?;
        Ok(report)
    }
}

#[cfg(test)]
mod tests;
