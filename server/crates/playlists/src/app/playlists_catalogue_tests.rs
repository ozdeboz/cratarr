//! The tests moved with the methods of `playlists_catalogue`.

#[cfg(test)]
mod catalogue {
    use cratarr_catalogue::catalogue::testing::identified;
    use cratarr_store::catalogue::testing::music_and_incoming;
    use cratarr_catalogue::catalogue::testing::walked_and_read;
    use cratarr_catalogue::catalogue_ext::{CatalogueLinks, CatalogueLines};
    use crate::app::playlists_catalogue::PlaylistsCatalogue;

    #[test]
    fn a_playlist_line_names_a_file_in_music_or_beside_it() {
        let (root, m, inc) = music_and_incoming();
        let cat = walked_and_read(vec![m.clone(), inc.clone()]);
        identified(&cat);
        assert_eq!(cat.place_of_line("A/01.mp3"), Some((0, "A/01.mp3".to_string())));
        assert_eq!(cat.place_of_line("../lidarr-music/X/New/01.flac"), Some((1, "X/New/01.flac".to_string())));
        assert_eq!(cat.place_of_line("../elsewhere/01.flac"), None, "in no folder");
        assert_eq!(cat.place_of_line("../../../../../../../../x"), None);
        cat.file().write_blocking(|cat_tx| cat.record_links(cat_tx, "jf", "lib", &[("i1".to_string(), 1, "X/New/01.flac".to_string())], 1)).unwrap();
        let lines = ["../lidarr-music/X/New/01.flac".to_string(), "../elsewhere/01.flac".to_string()];
        assert_eq!(cat.line_track_ids("jf", &lines).unwrap(), vec![Some("i1".to_string()), None]);
        assert_eq!(cat.line_rows("jf", &lines).unwrap()[0].track_id.as_deref(), Some("i1"));
        // And the other way round: a file's line, its file on the disk, a server id's line.
        assert_eq!(cat.line_of(cratarr_domain::ids::FolderKey::of_row(1), "X/New/01.flac").as_deref(), Some(lines[0].as_str()));
        assert_eq!(cat.line_of(cratarr_domain::ids::FolderKey::of_row(0), "A/01.mp3").as_deref(), Some("A/01.mp3"));
        assert_eq!(cat.line_of(cratarr_domain::ids::FolderKey::of_row(7), "A/01.mp3"), None, "no such folder");
        assert_eq!(cat.path_of_line(&lines[0]), Some(inc.join("X/New/01.flac")));
        assert_eq!(cat.lines_of("jf", &["i1".to_string()]).unwrap(), [lines[0].clone()].into_iter().collect());
        std::fs::remove_dir_all(&root).ok();
    }
}
