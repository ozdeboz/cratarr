//! Types, years and Classical into the files (0.13, the owner, 2026-10-31; decision 0092 and its amendment of 0089).
//! With the switch on, Cratarr's own records' files follow what Cratarr holds, found or set by hand:
//!
//! - **The release type and the extra types** ("album", "compilation"…), each a value of Vorbis `RELEASETYPE` (and
//!   Lidarr's `MUSICBRAINZ_ALBUMTYPE`, `retag`) or ID3v2's `TXXX:MusicBrainz Album Type`, as Picard writes them. What
//!   the files say now is MusicBrainz's word, never read as the type.
//! - **The album's year** (`DATE`) in a track that has none, and in every track where the year was set by hand.
//! - **"Classical"** among a classical record's genres: added, never taken away (no mark says whose a "Classical" is;
//!   the owner's choice).
//!
//! Nothing is written by itself (the owner: always asked): the switch only decides whether Health lists the records
//! whose files differ; the review sheet offers them (`proposal`), a run on the one path (`file_runs`) writes the ticked.

#[cfg(test)]
mod tests {
    use cratarr_record_writes::app::file_facts::proposal;

    /// A record's files are every file it is served from: `songs` holds one per track, and a fact is written to each.
    #[test]
    fn a_plan_reaches_a_file_with_no_row_in_songs() {
        let (dir, serve) = crate::app::testing::one_file_served("file-facts");
        serve
            .library
            .writer_for_tests()
            .execute_batch(
                "INSERT INTO copy_files SELECT folder, 'B/1.mp3', 'B', song, album, src, size, suffix, kbps, duration_ms, bpm,
                   rg_track_gain, rg_track_peak, rg_album_gain, rg_album_peak FROM copy_files",
            )
            .unwrap();
        let mut paths: Vec<std::path::PathBuf> = proposal(&serve.library, serve.catalogue(), &serve.userdata, None).unwrap().files.into_iter().map(|f| f.path).collect();
        paths.sort();
        assert_eq!(paths, [dir.join("A/1.mp3"), dir.join("B/1.mp3")]);
        std::fs::remove_dir_all(&dir).ok();
    }
}
