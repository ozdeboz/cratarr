//! Listening's rows as two artists are joined by hand, and as that is undone (MATCH.8): app does both in one transaction with
//! the crates' (OWN-3).

use anyhow::Result;
use cratarr_domain::ids::AccountId;
use cratarr_store::userdata::AnnotationRow;
use rusqlite::{Connection, OptionalExtension, params};

/// One account's row of the artist joined, its row of the other before (none: none), and the row the join wrote.
pub type JoinedRow = (AnnotationRow, Option<AnnotationRow>, AnnotationRow);

/// Each account's row of `from` made one with its row of `into`: the plays added, the higher rating and the heart kept.
pub fn join_rows(tx: &Connection, from: &str, into: &str) -> Result<Vec<JoinedRow>> {
    // SE2: the annotation rows made as their owner's.
    let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
    let rows = |item: &str| -> Result<Vec<AnnotationRow>> {
        let mut st = tx.prepare_cached("SELECT user, pid, play_count, play_date, rating, starred, starred_at, own_count, own_date FROM annotation WHERE item = ?1 AND kind = 'artist' ORDER BY user")?;
        let rows = st.query_map([item], |r| {
            Ok(AnnotationRow { user: AccountId::from_raw(r.get::<_, String>(0)?), pid: r.get(1)?, play_count: r.get(2)?, play_date: r.get(3)?, rating: r.get(4)?, starred: r.get(5)?, starred_at: r.get(6)?, own_count: r.get(7)?, own_date: r.get(8)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    };
    let (from_rows, into_rows) = (rows(from)?, rows(into)?);
    let mut joined = Vec::new();
    for f in &from_rows {
        let was = into_rows.iter().find(|r| r.user == f.user).cloned();
        let merged = match &was {
            Some(i) => AnnotationRow {
                user: f.user.clone(),
                pid: i.pid.clone().or(f.pid.clone()),
                play_count: i.play_count + f.play_count,
                play_date: i.play_date.max(f.play_date),
                rating: i.rating.max(f.rating),
                starred: i.starred.max(f.starred),
                starred_at: if i.starred.max(f.starred) != 0 { i.starred_at.max(f.starred_at) } else { None },
                own_count: i.own_count + f.own_count,
                own_date: i.own_date.max(f.own_date),
            },
            None => AnnotationRow { user: f.user.clone(), ..f.clone() },
        };
        tx.execute("DELETE FROM annotation WHERE user = ?1 AND item = ?2 AND kind = 'artist'", params![f.user.as_str(), into])?;
        tx.execute(
            "INSERT INTO annotation (user, item, kind, pid, play_count, play_date, rating, starred, starred_at, own_count, own_date) VALUES (?1, ?2, 'artist', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![merged.user.as_str(), into, merged.pid, merged.play_count, merged.play_date, merged.rating, merged.starred, merged.starred_at, merged.own_count, merged.own_date],
        )?;
        joined.push((f.clone(), was, merged));
    }
    tx.execute("DELETE FROM annotation WHERE item = ?1 AND kind = 'artist'", [from])?;
    Ok(joined)
}

/// What [`join_rows`] did, undone: `from`'s rows as they were, and of `into`'s only what the join wrote.
pub fn unjoin_rows(tx: &Connection, from: &str, into: &str, joined: &[JoinedRow]) -> Result<()> {
    // SE2: the annotation rows made as their owner's.
    let _listening = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Listening>();
    let put = |item: &str, r: &AnnotationRow| -> Result<()> {
        tx.execute(
            "INSERT OR REPLACE INTO annotation (user, item, kind, pid, play_count, play_date, rating, starred, starred_at, own_count, own_date) VALUES (?1, ?2, 'artist', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![r.user.as_str(), item, r.pid, r.play_count, r.play_date, r.rating, r.starred, r.starred_at, r.own_count, r.own_date],
        )?;
        Ok(())
    };
    for (from_row, was, merged) in joined {
        put(from, from_row)?;
        let now: Option<AnnotationRow> = tx
            .prepare_cached("SELECT user, pid, play_count, play_date, rating, starred, starred_at, own_count, own_date FROM annotation WHERE user = ?1 AND item = ?2 AND kind = 'artist'")?
            .query_row(params![from_row.user.as_str(), into], |r| {
                Ok(AnnotationRow { user: AccountId::from_raw(r.get::<_, String>(0)?), pid: r.get(1)?, play_count: r.get(2)?, play_date: r.get(3)?, rating: r.get(4)?, starred: r.get(5)?, starred_at: r.get(6)?, own_count: r.get(7)?, own_date: r.get(8)? })
            })
            .optional()?;
        // What stays on `into`: field by field, the join's value goes back to what it was there (none: empty), a later write's
        // stays (MATCH.8 (g): carol's heart on `into` after the join); a count keeps what came since, never the moved ones twice.
        let Some(now) = now else { continue };
        let empty = AnnotationRow { user: from_row.user.clone(), pid: None, play_count: 0, play_date: None, rating: 0, starred: 0, starred_at: None, own_count: 0, own_date: None };
        let before = was.as_ref().unwrap_or(&empty);
        let pick = |n: &Option<i64>, m: &Option<i64>, b: &Option<i64>| if n == m { *b } else { *n };
        let stays = if now == *merged {
            before.clone()
        } else {
            let heart = (now.starred, now.starred_at) != (merged.starred, merged.starred_at);
            AnnotationRow {
                user: from_row.user.clone(),
                pid: if now.pid == merged.pid { before.pid.clone() } else { now.pid.clone() },
                play_count: (now.play_count - merged.play_count + before.play_count).max(0),
                play_date: pick(&now.play_date, &merged.play_date, &before.play_date),
                rating: if now.rating == merged.rating { before.rating } else { now.rating },
                starred: if heart { now.starred } else { before.starred },
                starred_at: if heart { now.starred_at } else { before.starred_at },
                own_count: (now.own_count - merged.own_count + before.own_count).max(0),
                own_date: pick(&now.own_date, &merged.own_date, &before.own_date),
            }
        };
        if stays == empty {
            tx.execute("DELETE FROM annotation WHERE user = ?1 AND item = ?2 AND kind = 'artist'", params![from_row.user.as_str(), into])?;
        } else {
            put(into, &stays)?;
        }
    }
    Ok(())
}
