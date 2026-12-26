//! Playlists follow album actions (decisions 0011 §6, 0012, 0013): the journal's "playlists" handler.
//!
//! - Keep and Replace move files into Music: every playlist line naming a moved file names its new place. Undo puts
//!   the lines back.
//! - Delete leaves them: each entry is its track's (decision 0101 point 11), kept as missing until a file of it is
//!   there again (its Undo, an upgrade); nothing is taken out, so nothing is put back. Where another copy of the track
//!   stays it is not missing at all: it reads and plays from there (`Store::led_entries`), and the line follows
//!   (`follow_tracks`).
//!
//! Safe to repeat: what is done (and undone) is recorded per event in the journal.

#[cfg(any(test, feature = "test-utils"))]
use cratarr_store::catalogue::parts::folders::InUse;
#[cfg(test)]
use cratarr_store::{journal::Event, journal::Journal};

/// Test helpers, for this module's tests and those moved up with what they test.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    // Shared with the tests of the crates above (test-utils): idle where no test calls it.
    #![cfg_attr(not(test), allow(dead_code, unused_imports))]
    use std::path::PathBuf;

    use super::*;

    pub struct Dir(pub PathBuf);

    impl Dir {
        pub fn new(tag: &str) -> Self {
            let d = std::env::temp_dir().join(format!("cratarr-follow-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(d.join("Music")).unwrap();
            Self(d)
        }
        pub fn folders(&self) -> InUse {
            [(cratarr_domain::ids::FolderKey::of_row(0), self.0.join("Music")), (cratarr_domain::ids::FolderKey::of_row(1), self.0.join("incoming"))].into_iter().collect()
        }
        pub fn write(&self, name: &str, lines: &[&str]) {
            std::fs::write(self.0.join("Music").join(format!("{name}.m3u")), lines.join("\n") + "\n").unwrap();
        }
        pub fn read(&self, name: &str) -> Vec<String> {
            std::fs::read_to_string(self.0.join("Music").join(format!("{name}.m3u"))).unwrap().lines().map(str::to_string).collect()
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod tests {

    use super::testing::*;
    use super::*;
    use cratarr_playlists::app::follow::PLAYLISTS;
    use cratarr_playlists::app::follow::apply;
    use cratarr_base::app::follow::testing::mv;
    use cratarr_playlists::app::follow::undo;

    fn adopted() -> Event {
        Event::AlbumAdopted {
            source: "jellyfin".into(),
            album_id: "a".into(),
            title: "New".into(),
            from_dir: (1, "X/New".into()),
            to_dir: (0, "X - New (2020)".into()),
            moves: vec![mv(7, (1, "X/New/01.flac"), (0, "X - New (2020)/01.flac")), mv(8, (1, "X/New/02.flac"), (0, "X - New (2020)/02.flac"))],
            release_group: None,
            converted: Vec::new(),
        }
    }

    fn rejected() -> Event {
        Event::AlbumRejected {
            source: "jellyfin".into(),
            album_id: "a".into(),
            title: "New".into(),
            folder: cratarr_domain::ids::FolderKey::of_row(1),
            dir: "X/New".into(),
            token: "t".into(),
            release_group: None,
        }
    }

    #[tokio::test]
    async fn kept_tracks_keep_their_place_in_playlists_and_undo_puts_the_lines_back() {
        let d = Dir::new("keep");
        d.write("Mix", &["A/01.mp3", "../incoming/X/New/02.flac", "B/01.mp3", "../incoming/X/New/01.flac"]);
        d.write("Other", &["A/01.mp3"]);
        let (store, j) = (crate::playlists::new(d.0.join("Music")), Journal::open(None).unwrap());
        let id = j.write_blocking(|tx| j.record(tx, 100, &adopted(), None)).unwrap();
        let entry = j.get(id).unwrap().unwrap();
        // The playlists changed, by their ids (decision 0101).
        assert_eq!(apply(&[&store], &d.folders(), &j, &entry).await.unwrap(), vec![store.key("Mix").as_str().to_string()]);
        assert_eq!(d.read("Mix"), ["A/01.mp3", "X - New (2020)/02.flac", "B/01.mp3", "X - New (2020)/01.flac"]);
        assert!(apply(&[&store], &d.folders(), &j, &entry).await.unwrap().is_empty(), "once");
        assert!(j.pending(PLAYLISTS, 0).unwrap().is_empty());
        j.write_blocking(|tx| j.mark_undone(tx, id, 200, None)).unwrap();
        let entry = j.get(id).unwrap().unwrap();
        assert_eq!(undo(&[&store], &d.folders(), &j, &entry).await.unwrap(), vec![store.key("Mix").as_str().to_string()]);
        assert_eq!(d.read("Mix"), ["A/01.mp3", "../incoming/X/New/02.flac", "B/01.mp3", "../incoming/X/New/01.flac"]);
        assert!(undo(&[&store], &d.folders(), &j, &entry).await.unwrap().is_empty(), "once");
    }

    #[tokio::test]
    async fn a_deleted_albums_tracks_stay_in_every_playlist_missing_and_undo_changes_nothing() {
        let d = Dir::new("delete");
        let lines = ["A/01.mp3", "../incoming/X/New/02.flac", "B/01.mp3", "../incoming/X/New/01.flac"];
        d.write("Mix", &lines);
        let (store, j) = (crate::playlists::new(d.0.join("Music")), Journal::open(None).unwrap());
        let id = j.write_blocking(|tx| j.record(tx, 100, &rejected(), None)).unwrap();
        assert!(apply(&[&store], &d.folders(), &j, &j.get(id).unwrap().unwrap()).await.unwrap().is_empty());
        assert_eq!(d.read("Mix"), lines, "each entry stays its track's (decision 0101 point 11)");
        j.write_blocking(|tx| j.mark_undone(tx, id, 200, None)).unwrap();
        assert!(undo(&[&store], &d.folders(), &j, &j.get(id).unwrap().unwrap()).await.unwrap().is_empty());
        assert_eq!(d.read("Mix"), lines);
    }
}
