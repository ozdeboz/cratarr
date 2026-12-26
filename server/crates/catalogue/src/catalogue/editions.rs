//! F12.1 (the owner: "One card, 2 editions"): which records are editions of one album, so the pages show them as one card (an
//! artist's page, search's Records, a label's page) and an album's page lists them. Display only: never a join or a merge (Q8: two
//! tracklists are two records).

use anyhow::Result;
use rusqlite::{Connection, params};
use cratarr_domain::incoming::TrackFacts;

/// A record's live tracks as Replace pairs them (`incoming::pair`, as RF2's `Serve::paired_editions` reads a copy): each by its first
/// present file's named tags and length, its place the record's where the tags give none. In track order.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
pub fn tracks_in(db: &Connection, record: i64) -> Result<Vec<TrackFacts>> {
    let rows: Vec<(i64, Option<i64>, Option<i64>, Option<i64>, Option<String>, Option<i64>)> = db
        .prepare_cached(&format!(
            "SELECT t.id, t.disc, t.number, f.folder, f.rel, f.duration_ms FROM tracks t LEFT JOIN files f ON f.track = t.id AND {}
             WHERE t.record = ?1 AND t.retired_at IS NULL ORDER BY t.disc, t.number, t.id, f.folder, f.rel",
            cratarr_store::catalogue::PRESENT_F
        ))?
        .query_map([record], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut tags = db.prepare_cached("SELECT name, value FROM tags WHERE folder = ?1 AND rel = ?2 AND name IS NOT NULL ORDER BY n")?;
    let mut out = Vec::new();
    let mut last = None;
    for (track, disc, number, folder, rel, ms) in rows {
        if last == Some(track) {
            continue;
        }
        last = Some(track);
        let named: Vec<(String, String)> = match (folder, &rel) {
            (Some(folder), Some(rel)) => tags.query_map(params![folder, rel], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?,
            _ => Vec::new(),
        };
        let mut facts = TrackFacts::of(&cratarr_domain::naming::Tags(named), rel.as_deref().unwrap_or_default(), ms.and_then(|m| u64::try_from(m).ok()).filter(|m| *m > 0));
        facts.disc = facts.disc.or(disc.and_then(|d| u32::try_from(d).ok()));
        facts.number = facts.number.or(number.and_then(|n| u32::try_from(n).ok()));
        out.push(facts);
    }
    Ok(out)
}
