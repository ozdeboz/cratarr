//! The library (decision 0011): the servers in use and where their music lies, the folders behind the libraries in
//! use, the Music folder's playlist store and the catalogue. The other services read it; changes to the servers go
//! through `switch_to`, one at a time.
#[cfg(test)]
use std::sync::Arc;
#[cfg(test)]
use cratarr_store::{
    settings::Libraries, settings::LibrarySetting, settings::SourceConfig,
};
#[cfg(test)]
use cratarr_domain::settings::LibraryKind;

#[cfg(test)]
mod switched_off_tests {
    use super::*;
    use cratarr_base::app::library::Library;
    use cratarr_catalogue::catalogue_ext::CatalogueFolders;

    /// CU17 (LI8's sweep): a source of Cratarr's own is handed its folders' ids at every start, whatever shape its settings are in
    /// (a 0.17 path here), so it never names a library by its folder's path.
    #[tokio::test]
    async fn cratarrs_own_source_names_its_libraries_by_id_at_every_start() {
        let d = std::env::temp_dir().join(format!("cratarr-by-id-{}", std::process::id()));
        std::fs::create_dir_all(d.join(cratarr_playlists::playlists::PLAYLIST_DIR)).unwrap();
        let music = d.join("music").to_string_lossy().into_owned();
        let values = [("folders".to_string(), serde_json::json!([music]))].into_iter().collect();
        let cfg = SourceConfig { id: "cratarr".into(), kind: cratarr_core::source::cratarr::KIND.id.into(), enabled: true, libraries: Libraries(vec![LibrarySetting::new(music.clone(), LibraryKind::Main)]), values };
        let db = Arc::new(cratarr_store::userdata::UserData::open(None).unwrap());
        let lib = Library::new(None, Some(d.to_string_lossy().into_owned()), vec![cfg], Default::default(), None, db, None, cratarr_discography::discography_catalogue::open_steps::testing::open_as_top(None), || Ok(false), crate::source::cratarr::own_source(Some(&crate::app::app_serve::testing::with_empty_catalogue()))).await.unwrap();
        let id = lib.catalogue().ids_by_path().unwrap().get(&music).copied().expect("the start gives its folder an id");
        let source = lib.live()[0].source.clone().expect("started");
        let named: Vec<String> = source.libraries().await.unwrap().into_iter().map(|l| l.id).collect();
        assert_eq!(named, [id.to_string()], "by its folder's id, never its path");
        let _ = std::fs::remove_dir_all(&d);
    }
}
