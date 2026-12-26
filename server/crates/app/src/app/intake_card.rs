//! The intake card (0.14, the owner, 2026-11-02): a record waiting in an Incoming library, checked before Keep. Its
//! header (title, artist, year, format, where it came from), its checks on top (each green, amber or red with one
//! sentence), its tracks under (length beside the reference's, a small waveform, where to hear its start, middle and
//! end), and what Cratarr suggests: Keep where every check is green and AcoustID agrees. Nothing is written or moved
//! before the yes (Keep, Replace or Delete, as Incoming has them; one journal Undo).
//!
//! What is slow to learn is heard once per record in the background and kept (`intake_heard`): each track decoded
//! whole (frames that would not decode, clipping, clicks, a lossy wall) and AcoustID's recordings for it. A card shows
//! those checks waiting until then.

#[cfg(test)]
use cratarr_domain::ids::FolderKey;

#[cfg(test)]
mod tests {

    use super::*;
    use cratarr_incoming::app::intake_card::Track;

    /// A copy that does not play has no rows in `songs`: all there is of it is its files, and a card about it must list those,
    /// in the order their own tags give.
    #[test]
    fn the_card_lists_its_copys_files() {
        let (root, cat, lib) = crate::serve::listener::testing::built("card", &[("Kept/1.flac", "Album", "One"), ("Kept/2.flac", "Album", "Two"), ("Other/1.flac", "Else", "Three")]);
        let album = lib.album_in(cratarr_domain::ids::FolderKey::of_row(0), "Kept").unwrap().unwrap();
        cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(0), "Kept/1.flac", &[("album", "Album"), ("title", "One, by its tag"), ("tracknumber", "2/9"), ("discnumber", "1")]);
        cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(0), "Kept/2.flac", &[("album", "Album"), ("title", "Two, by its tag"), ("tracknumber", "1/9"), ("discnumber", "1")]);
        lib.writer_for_tests().execute("DELETE FROM songs WHERE rel LIKE 'Kept/%'", []).unwrap();
        let tracks: Vec<Track> = cratarr_base::app::renumber_base::copy_tracks(&lib, &cat, &album, FolderKey::of_row(0), "Kept").unwrap().into_iter().map(Track::from).collect();
        assert_eq!(tracks.iter().map(|t| (t.place.1.as_str(), t.title.as_str(), t.no)).collect::<Vec<_>>(), [("Kept/2.flac", "Two, by its tag", Some(1)), ("Kept/1.flac", "One, by its tag", Some(2))]);
        assert_eq!(tracks[0].path, root.join("Kept/2.flac"));
        std::fs::remove_dir_all(&root).ok();
    }
}
