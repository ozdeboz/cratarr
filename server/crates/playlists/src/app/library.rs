//! The library (decision 0011): the servers in use and where their music lies, the folders behind the libraries in
//! use, the Music folder's playlist store and the catalogue. The other services read it; changes to the servers go
//! through `switch_to`, one at a time.

#[cfg(test)]
use cratarr_domain::ids::FolderKey;
#[cfg(test)]
use std::sync::Arc;

#[cfg(test)]
mod switched_off_tests {
    use super::*;
    use cratarr_base::app::library::Library;

    /// 0101 point 1: a main library's folder is one of the catalogue's first ones, the main libraries' (Keep's and
    /// Replace's targets, out of Lidarr's reach); while no server has answered, the last main folder stands in.
    #[tokio::test]
    async fn the_main_libraries_folders_are_the_catalogues_first() {
        let d = std::env::temp_dir().join(format!("cratarr-mains-{}", std::process::id()));
        std::fs::create_dir_all(d.join(crate::playlists::PLAYLIST_DIR)).unwrap();
        let db = Arc::new(cratarr_store::userdata::UserData::open(None).unwrap());
        let lib = Library::new(None, Some(d.to_string_lossy().into_owned()), Vec::new(), Default::default(), None, db, None, cratarr_discography::discography_catalogue::open_steps::testing::open_as_top(None), || Ok(false), cratarr_base::source::none_of_its_own()).await.unwrap();
        assert_eq!(lib.main_folders(), [0]);
        assert!(lib.is_main(FolderKey::of_row(0)));
        assert!(!lib.is_main(FolderKey::of_row(1)) && !lib.is_main(FolderKey::of_row(-1)), "no folder there");
        let _ = std::fs::remove_dir_all(&d);
    }
}
