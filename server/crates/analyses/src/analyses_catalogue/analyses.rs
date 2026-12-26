//! What the trait's methods from `store`'s `catalogue::parts::analyses` read of their own file, as it held it.
use cratarr_domain::ids::FolderKey;
use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use cratarr_store::catalogue::{Catalogue, PRESENT_F};
use cratarr_store::catalogue::parts::analyses::blocks_bytes;
use cratarr_store::catalogue::parts::analyses::blocks_from;
use crate::analyses_catalogue::AnalysesCatalogue;

/// A file's beats and downbeats by Beat this! (decision 0049, amended), as heard: milliseconds from the start.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BeatThisRow {
    pub folder: FolderKey,
    pub rel: String,
    pub size: u64,
    pub mtime: i64,
    pub beats: Vec<u32>,
    pub downbeats: Vec<u32>,
}

/// A track's AudioMuse analysis as kept (decision 0054): AudioMuse's own words for it (`app::audiomuse` reads them).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioMuseRow {
    pub track: i64,
    pub energy: Option<f64>,
    /// "D minor".
    pub key: Option<String>,
    /// AudioMuse's style tags with their scores, as it writes them.
    pub style: Option<String>,
    /// CLAP's moods with their scores, as AudioMuse writes them.
    pub moods: Option<String>,
    /// The similarity vector: little-endian 32-bit floats.
    pub embedding: Option<Vec<u8>>,
}

pub(super) fn audiomuse_row(r: &rusqlite::Row) -> rusqlite::Result<AudioMuseRow> {
    Ok(AudioMuseRow { track: r.get(0)?, energy: r.get(1)?, key: r.get(2)?, style: r.get(3)?, moods: r.get(4)?, embedding: r.get(5)? })
}

// The analysis' columns as `analysis_row` reads them (the struct's order).
/// The shape's columns come from `analysis_shape s`, joined by every query that names these.
pub(super) const ANALYSIS_COLS: &str =
    "a.version, a.duration_secs, a.loudness_lufs, a.track_gain_db, a.track_peak, s.blocks, a.bpm, a.bpm_confidence, s.waveform, a.complete, a.four";
/// The join `ANALYSIS_COLS` needs, after `analysis a`.
pub(super) const SHAPE_JOIN: &str = "LEFT JOIN analysis_shape s ON s.folder = a.folder AND s.rel = a.rel";

/// 0.17's step's part `band_wave` done (M1, `Catalogue::band_waves_apart`), its report the waves apart.
pub(crate) const BAND_WAVE_MARK: &str = "017:band_wave";
/// The part `band_wave` says how many waves are apart once past each this many (W1): a few lines on production's 5,000.
pub(super) const BAND_WAVES_SAID: u64 = 5_000;
/// The one read of the shape where the part `band_wave` was marked by hand (P6, `Catalogue::copy_kept_band_wave`): one row by its
/// key, the file being worked on.
pub(crate) const KEPT_BAND_WAVE: &str = "SELECT band_wave FROM analysis_shape WHERE folder = ?1 AND rel = ?2";

/// The analysis pass's question (M1): present files with an analysis as they are now and no waveform in three bands of this
/// form (`?2`) nor the mark of one that failed (`?3`), newest music first. `analysis_band_wave` is read through its index of
/// forms (`INDEXED BY`, whatever the planner would guess), so no wave is read, and `analysis_shape`, whose rows hold the
/// visuals' signals behind which 0.16.2 kept the wave, not at all.
pub(crate) fn without_band_wave_sql() -> String {
    format!(
        "SELECT f.folder, f.rel, f.size, f.mtime FROM files f
           JOIN analysis a ON a.folder = f.folder AND a.rel = f.rel AND a.size = f.size AND a.mtime = f.mtime
           LEFT JOIN analysis_band_wave w INDEXED BY analysis_band_wave_form ON w.folder = a.folder AND w.rel = a.rel
           LEFT JOIN tracks t ON t.id = f.track
         WHERE {PRESENT_F} AND f.state = ?1 AND (a.complete IS NULL OR a.complete != 0)
           AND (w.form IS NULL OR w.form NOT IN (?2, ?3))
         ORDER BY t.born DESC, f.mtime DESC LIMIT ?4"
    )
}

pub(super) fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub(super) fn store_analysis(db: &Connection, folder: FolderKey, rel: &str, size: u64, mtime: i64, a: &crate::analysis::Analysis, now: i64) -> Result<()> {
    db.prepare_cached(
        "INSERT OR REPLACE INTO analysis (folder, rel, size, mtime, version, duration_secs, loudness_lufs, track_gain_db,
           track_peak, bpm, bpm_confidence, waveform, blocks, analysed_at, complete, four)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, NULL, NULL, ?12, ?13, ?14)",
    )?
    .execute(params![
        folder.number(),
        rel,
        size as i64,
        mtime,
        a.version,
        a.duration_secs,
        a.loudness_lufs,
        a.track_gain_db,
        a.track_peak,
        a.bpm,
        a.bpm_confidence,
        now,
        a.complete,
        a.rhythm.map(|r| r.four)
    ])?;
    db.prepare_cached("INSERT OR REPLACE INTO analysis_shape (folder, rel, waveform, blocks, beats) VALUES (?1, ?2, ?3, ?4, ?5)")?
        .execute(params![folder.number(), rel, a.waveform, blocks_bytes(&a.blocks), a.beats.as_ref().map(|b| b.0.as_slice())])?;
    // The old analysis' waveform in three bands goes with it, as what the shape's row held goes as it is replaced (M1).
    db.prepare_cached("DELETE FROM analysis_band_wave WHERE folder = ?1 AND rel = ?2")?.execute(params![folder.number(), rel])?;
    Ok(())
}

pub(super) fn analysis_row(r: &rusqlite::Row) -> rusqlite::Result<crate::analysis::Analysis> {
    analysis_row_at(r, 0)
}

/// An analysis from `ANALYSIS_COLS` starting at column `at`.
pub(super) fn analysis_row_at(r: &rusqlite::Row, at: usize) -> rusqlite::Result<crate::analysis::Analysis> {
    let blocks = blocks_from(r.get_ref(at + 5)?);
    Ok(crate::analysis::Analysis {
        version: r.get(at)?,
        duration_secs: r.get::<_, Option<f64>>(at + 1)?.unwrap_or(0.0),
        loudness_lufs: r.get::<_, Option<f64>>(at + 2)?.unwrap_or(0.0) as f32,
        track_gain_db: r.get::<_, Option<f64>>(at + 3)?.unwrap_or(0.0) as f32,
        track_peak: r.get::<_, Option<f64>>(at + 4)?.unwrap_or(0.0) as f32,
        blocks,
        bpm: r.get::<_, Option<f64>>(at + 6)?.map(|b| b as f32),
        bpm_confidence: r.get::<_, Option<f64>>(at + 7)?.unwrap_or(0.0) as f32,
        waveform: r.get::<_, Option<Vec<u8>>>(at + 8)?.unwrap_or_default(),
        complete: r.get(at + 9)?,
        rhythm: r.get::<_, Option<f64>>(at + 10)?.map(|f| crate::analysis::rhythm::Rhythm { four: f as f32 }),
        // Read apart (`Catalogue::beats_of`): a few kilobytes no list needs.
        beats: None,
    })
}

/// The rows of `analysis_shape` the part `band_wave` reads at a time (M1): a batch a transaction.
pub const BAND_WAVE_BATCH: usize = 500;

/// The part `band_wave` (M1): the waveforms in three bands apart from the visuals' signals, once. Blocking.
pub fn band_waves(cat: &Catalogue) -> Result<()> {
    let started = std::time::Instant::now();
    if let Some(apart) = cat.band_waves_apart(BAND_WAVE_BATCH, &|| Ok(())).context("0.17's step, part band_wave")? {
        tracing::info!(target: "library", band_waves = apart, secs = started.elapsed().as_secs(), "0.17's step: the waveforms in three bands apart from the visuals' signals");
    }
    Ok(())
}

/// The albums' gains from their tracks' analyses (`analysis::AlbumGain` over their loudness blocks; decision 0035), for the
/// served rows (`cratarr_core::gains`): the analyses' owner's answer.
pub struct Gains;

impl cratarr_core::gains::AlbumGains for Gains {
    fn album_gains(&self, db: &Connection, folder: FolderKey, dir: Option<&str>) -> Result<std::collections::HashMap<String, (f32, f32)>> {
        let range = cratarr_catalogue::catalogue_ext::served::rel_range(dir);
        let (lo, hi) = range.clone().unzip();
        let within = if range.is_some() { " AND f.rel >= ?2 AND f.rel < ?3" } else { " AND ?2 IS NULL AND ?3 IS NULL" };
        // By path, so between a folder's files come its own subfolders' alone: an album adds up while the walk is inside its folder, and what
        // is held is the few albums the walk is in, never every track's analysis.
        let mut st = db.prepare(&format!(
            "SELECT f.rel, a.version, a.complete, a.track_peak, s.blocks FROM files f
               LEFT JOIN analysis a ON a.folder = f.folder AND a.rel = f.rel AND a.size = f.size AND a.mtime = f.mtime
               {SHAPE_JOIN}
             WHERE {PRESENT_F} AND f.folder = ?1 AND {}{within}
             ORDER BY f.rel",
            cratarr_catalogue::catalogue_ext::served::served("f.")
        ))?;
        let mut gains = std::collections::HashMap::new();
        let mut open: Vec<(String, Option<crate::analysis::AlbumGain>)> = Vec::new();
        let mut close = |(dir, album): (String, Option<crate::analysis::AlbumGain>)| {
            if let Some(gain) = album.and_then(|a| a.of()) {
                gains.insert(dir, gain);
            }
        };
        let mut rows = st.query(params![folder.number(), lo, hi])?;
        while let Some(r) = rows.next()? {
            let rel = r.get_ref(0)?.as_str()?;
            let in_dir = cratarr_domain::dir_of(rel);
            if dir.is_some_and(|d| in_dir != d) {
                continue;
            }
            let inside = |d: &str| d.is_empty() || rel.strip_prefix(d).is_some_and(|rest| rest.starts_with('/'));
            while let Some(done) = open.pop_if(|(d, _)| !inside(d)) {
                close(done);
            }
            if open.last().is_none_or(|(d, _)| d != in_dir) {
                open.push((in_dir.to_string(), Some(crate::analysis::AlbumGain::default())));
            }
            let Some((_, album)) = open.last_mut() else { continue };
            // A track without an analysis (the version: NULL, the LEFT JOIN): the album waits. One whose analysis covers only part of it: as a
            // track without one (decision 0035, 2026-10-17).
            let whole = r.get::<_, Option<i64>>(1)?.is_some() && r.get::<_, Option<bool>>(2)? != Some(false);
            match album {
                Some(a) if whole => a.add(&blocks_from(r.get_ref(4)?), r.get::<_, Option<f64>>(3)?.unwrap_or(0.0) as f32),
                _ => *album = None,
            }
        }
        open.into_iter().for_each(close);
        Ok(gains)
    }
}

/// AudioMuse's row of track `goes` is `stays`'s, which keeps its own where it has one.
pub fn audiomuse_follows(tx: &Connection, goes: i64, stays: i64) -> Result<()> {
    // SE2 (Q1): AudioMuse's rows are the media's.
    let _media = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Media>();
    tx.execute("UPDATE OR IGNORE audiomuse SET track = ?2 WHERE track = ?1", params![goes, stays])?;
    tx.execute("DELETE FROM audiomuse WHERE track = ?1", [goes])?;
    Ok(())
}
