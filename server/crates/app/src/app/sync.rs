//! Playlist sync (decisions 0012, 0014): each playlist is kept in Cratarr's own database (decision 0101), out of the
//! media server's reach, and has an editable copy in accounts on the server, each kept in step both ways. Nothing is set per playlist but whether it is shared:
//! - **your account** (per server: its setting, else the server's administrator) has every playlist, and every
//!   playlist made there (in Finamp) comes into Cratarr;
//! - **a shared playlist** is in every account; someone else taking it out of their account takes it out for them
//!   only. Other accounts' own playlists stay theirs.
//!
//! The engine below (`sync_server`) keeps one account's copies in step: a pass compares each copy with the list both
//! last agreed on and merges (`playlist_merge`). When both sides changed the order or the name between two passes, the
//! server's leads: it does not say when it saved its copy, so which change came last cannot be told.
//!
//! Every step is safe to repeat and to interrupt (the next pass finishes or undoes it, never guesses):
//! - a link is matched by the server copy's id, and remembers both agreed names, so a rename made on either side is
//!   told apart from a deletion even when the pass that carried it out was cut short;
//! - a rename made in Cratarr is recorded before the playlist is renamed;
//! - a listing on either side that suddenly lacks most linked playlists is not believed (no mass deletion);
//! - a playlist edited while a pass merged is left for the next pass;
//! - a server copy made but not yet remembered is found again by its name, not made twice;
//! - a playlist deleted because its server copy went can be restored in Cratarr;
//! - one playlist's problem is its own: the others go on, and the page shows it on that playlist's copy.

#[cfg(test)]
use cratarr_domain::ids::AccountId;
#[cfg(test)]
use std::path::PathBuf;
#[cfg(test)]
use std::sync::Arc;

#[cfg(test)]
use anyhow::{Result, bail};
#[cfg(test)]
use cratarr_store::catalogue::Catalogue;
#[cfg(test)]
use cratarr_playlists::playlists::Store;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_core::source::Source;
#[cfg(test)]
use cratarr_playlists::{
    sync_state::Kind, sync_state::SyncState, sync_state::Target,
};

/// Test helpers, for this module's tests and those moved up with what they test.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    // Shared with the tests of the crates above (test-utils): idle where no test calls it.
    #![cfg_attr(not(test), allow(dead_code, unused_imports))]
    use super::*;
    use cratarr_core::{source::Fut, source::OwnPlaylist};
    use std::sync::Mutex;

    /// A server keeping playlists in memory; every change bumps the playlist's stamp.
    #[derive(Default)]
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    pub struct Fake {
        pub lists: Mutex<Vec<(String, String, Vec<String>, u32)>>, // id, name, items, version
        /// Writes to these playlists fail (a server refusing one playlist).
        pub refuse: Mutex<Vec<String>>,
    }

    impl Fake {
        pub fn edit(&self, name: &str, f: impl FnOnce(&mut Vec<String>)) {
            let mut l = self.lists.lock().unwrap();
            let p = l.iter_mut().find(|p| p.1 == name).unwrap();
            f(&mut p.2);
            p.3 += 1;
        }
        /// A change the server does not stamp.
        pub fn edit_quietly(&self, name: &str, f: impl FnOnce(&mut Vec<String>)) {
            let mut l = self.lists.lock().unwrap();
            f(&mut l.iter_mut().find(|p| p.1 == name).unwrap().2);
        }
        pub fn names(&self) -> Vec<String> {
            let mut n: Vec<String> = self.lists.lock().unwrap().iter().map(|p| p.1.clone()).collect();
            n.sort();
            n
        }
        pub fn items(&self, name: &str) -> Vec<String> {
            self.lists.lock().unwrap().iter().find(|p| p.1 == name).map(|p| p.2.clone()).unwrap_or_default()
        }
        /// A rename made in Finamp (signed in): same id.
        pub fn rename_in_finamp(&self, id: &str, name: &str) {
            let mut l = self.lists.lock().unwrap();
            let p = l.iter_mut().find(|p| p.0 == id).unwrap();
            p.1 = name.to_string();
            p.3 += 1;
        }
    }

    impl Source for Fake {
        cratarr_core::says_nothing!(status, options, libraries, sample_paths, now_playing, track, playlists_changed);
        fn own_playlists<'a>(&'a self, _user: &'a str) -> Fut<'a, Vec<OwnPlaylist>> {
            Box::pin(async move {
                Ok(self
                    .lists
                    .lock()
                    .unwrap()
                    .iter()
                    .map(|(id, name, _, v)| OwnPlaylist { id: id.clone(), name: name.clone(), stamp: Some(format!("v{v}")) })
                    .collect())
            })
        }
        fn playlist_tracks<'a>(&'a self, _user: &'a str, id: &'a str) -> Fut<'a, Vec<String>> {
            Box::pin(async move { Ok(self.lists.lock().unwrap().iter().find(|p| p.0 == id).map(|p| p.2.clone()).unwrap_or_default()) })
        }
        fn create_playlist<'a>(&'a self, _user: &'a str, name: &'a str, ids: &'a [String]) -> Fut<'a, String> {
            Box::pin(async move {
                let mut l = self.lists.lock().unwrap();
                let id = format!("p{}", l.len() + 1);
                l.push((id.clone(), name.to_string(), ids.to_vec(), 1));
                Ok(id)
            })
        }
        fn set_playlist_tracks<'a>(&'a self, _user: &'a str, id: &'a str, ids: &'a [String]) -> Fut<'a, ()> {
            Box::pin(async move {
                if self.refuse.lock().unwrap().iter().any(|r| r == id) {
                    anyhow::bail!("refused");
                }
                let mut l = self.lists.lock().unwrap();
                let p = l.iter_mut().find(|p| p.0 == id).unwrap();
                p.2 = ids.to_vec();
                p.3 += 1;
                Ok(())
            })
        }
        /// As Jellyfin with an API key: a new playlist under the new name, the old one deleted.
        fn rename_playlist<'a>(&'a self, _user: &'a str, id: &'a str, name: &'a str) -> Fut<'a, String> {
            Box::pin(async move {
                let mut l = self.lists.lock().unwrap();
                let i = l.iter().position(|p| p.0 == id).unwrap();
                let old = l.remove(i);
                let new_id = format!("{}r", old.0);
                l.push((new_id.clone(), name.to_string(), old.2, 1));
                Ok(new_id)
            })
        }
        fn delete_playlist<'a>(&'a self, id: &'a str) -> Fut<'a, ()> {
            Box::pin(async move {
                self.lists.lock().unwrap().retain(|p| p.0 != id);
                Ok(())
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;
    use cratarr_playlists::app::sync::COPIES_PER_PASS;
    use cratarr_playlists::app::sync::Verify;
    use cratarr_base::app::sync::testing::lines;
    use cratarr_playlists::app::sync::sync_server;
    use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueScan, CatalogueLinks, CatalogueTracks};

    /// A Music folder with four tracks, catalogued, identified and linked to server ids "s1".."s4".
    fn library() -> (PathBuf, Arc<Catalogue>, Store) {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let d = std::env::temp_dir().join(format!("cratarr-sync-{}-{n}", std::process::id()));
        std::fs::create_dir_all(d.join("A")).unwrap();
        for i in 1..=4 {
            std::fs::write(d.join(format!("A/0{i}.mp3")), format!("track {i}")).unwrap();
        }
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![d.clone()]).unwrap());
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        let links: Vec<(String, i64, String)> = (1..=4).map(|i| (format!("s{i}"), 0, format!("A/0{i}.mp3"))).collect();
        cat.file().write_blocking(|cat_tx| cat.record_links(cat_tx, "srv", "lib", &links, 1)).unwrap();
        let store = crate::playlists::new(&d);
        (d, cat, store)
    }

    fn me() -> Kind {
        Kind::User { source: "srv".into(), user: "me".into() }
    }

    /// Every playlist here linked to "me" on "srv" (what 0012 did for all of them), then one pass; what it left undone
    /// is its error.
    async fn run(store: &Store, cat: &Arc<Catalogue>, srv: &Fake, state: &SyncState) -> Result<()> {
        let linked: Vec<String> = state.targets().unwrap().into_iter().map(|t| t.playlist).collect();
        for p in store.view(None).await.unwrap().into_iter().filter(|p| !linked.contains(&p.name)) {
            let t = Target { playlist: p.name, kind: me(), copy: None };
            state.put_target(&t).unwrap();
        }
        let undone = sync_server(store, cat.clone(), srv, state, "srv", "me", true, Verify::None).await?;
        if !undone.is_empty() {
            bail!("undone: {undone:?}");
        }
        Ok(())
    }

    #[tokio::test]
    async fn files_and_server_playlists_stay_in_step_both_ways() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        store.create("Chill").await.unwrap();
        store.set_entries("Chill", &lines(&["A/01.mp3", "gone/x.mp3", "A/02.mp3"])).await.unwrap();
        let sync = || run(&store, &cat, &srv, &state);

        // First pass: the server copy is made, with what the server knows (not the missing track).
        sync().await.unwrap();
        assert_eq!(srv.items("Chill"), lines(&["s1", "s2"]));

        // Added in Finamp: the file gets it, the missing line stays where it was.
        srv.edit("Chill", |v| v.push("s3".into()));
        sync().await.unwrap();
        assert_eq!(store.entries("Chill").await.unwrap(), lines(&["A/01.mp3", "gone/x.mp3", "A/02.mp3", "A/03.mp3"]));

        // Removed in Cratarr: gone from the server too.
        store.set_entries("Chill", &lines(&["A/01.mp3", "gone/x.mp3", "A/03.mp3"])).await.unwrap();
        sync().await.unwrap();
        assert_eq!(srv.items("Chill"), lines(&["s1", "s3"]));

        // Nothing changed: nothing is written.
        let before = srv.lists.lock().unwrap()[0].3;
        sync().await.unwrap();
        sync().await.unwrap();
        assert_eq!(srv.lists.lock().unwrap()[0].3, before);

        // Reordered in Finamp: the file follows.
        srv.edit("Chill", |v| v.reverse());
        sync().await.unwrap();
        assert_eq!(store.entries("Chill").await.unwrap(), lines(&["A/03.mp3", "A/01.mp3", "gone/x.mp3"]));
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn made_renamed_and_deleted_on_either_side() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        let sync = || run(&store, &cat, &srv, &state);
        // Made in Finamp: a file appears.
        srv.create_playlist("me", "Road", &lines(&["s4", "s1"])).await.unwrap();
        sync().await.unwrap();
        assert_eq!(store.entries("Road").await.unwrap(), lines(&["A/04.mp3", "A/01.mp3"]));
        // Renamed in Finamp: the file follows, keeping its content.
        srv.rename_in_finamp("p1", "Drive");
        sync().await.unwrap();
        assert_eq!(store.entries("Drive").await.unwrap(), lines(&["A/04.mp3", "A/01.mp3"]));
        assert!(store.entries("Road").await.is_err());
        // Deleted in Cratarr: deleted on the server.
        store.delete("Drive").await.unwrap();
        sync().await.unwrap();
        assert!(srv.lists.lock().unwrap().is_empty());
        // Deleted in Finamp: the file goes (and can be restored in Cratarr).
        store.create("Gym").await.unwrap();
        sync().await.unwrap();
        let id = srv.lists.lock().unwrap()[0].0.clone();
        srv.delete_playlist(&id).await.unwrap();
        sync().await.unwrap();
        assert!(store.entries("Gym").await.is_err());
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn an_interrupted_rename_is_finished_or_undone_never_taken_for_a_deletion() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        let sync = || run(&store, &cat, &srv, &state);
        store.create("Chill").await.unwrap();
        sync().await.unwrap();
        // Renamed on the server, and the pass that renamed the file was cut short before it remembered.
        srv.rename_in_finamp("p1", "Calm");
        store.rename("Chill", "Calm").await.unwrap();
        sync().await.unwrap();
        assert_eq!(srv.lists.lock().unwrap().len(), 1, "not deleted, not made twice");
        assert!(store.entries("Calm").await.is_ok());
        // A rename here recorded, but the file rename never happened: back to the file's name, nothing lost.
        state.rename("Calm", "Quiet").unwrap();
        sync().await.unwrap();
        assert!(store.entries("Calm").await.is_ok());
        assert_eq!(srv.lists.lock().unwrap()[0].1, "Calm");
        // A rename here carried out: the server copy follows.
        state.rename("Calm", "Quiet").unwrap();
        store.rename("Calm", "Quiet").await.unwrap();
        sync().await.unwrap();
        assert_eq!(srv.lists.lock().unwrap()[0].1, "Quiet");
        assert_eq!(srv.lists.lock().unwrap().len(), 1);
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn a_server_copy_made_but_not_remembered_is_not_made_twice() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        store.create("Chill").await.unwrap();
        store.set_entries("Chill", &lines(&["A/01.mp3"])).await.unwrap();
        // The server copy exists (made by a pass cut short before remembering it).
        srv.create_playlist("me", "Chill", &lines(&["s1"])).await.unwrap();
        run(&store, &cat, &srv, &state).await.unwrap();
        run(&store, &cat, &srv, &state).await.unwrap();
        assert_eq!(srv.lists.lock().unwrap().len(), 1);
        assert_eq!(srv.items("Chill"), lines(&["s1"]));
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn playlists_that_suddenly_went_do_not_delete_the_server_copies() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        for n in ["A1", "A2", "A3", "A4"] {
            store.create(n).await.unwrap();
        }
        run(&store, &cat, &srv, &state).await.unwrap();
        // Gone from under the links at once, as a store opened before its playlists were brought in shows them.
        for n in ["A1", "A2", "A3"] {
            store.delete(n).await.unwrap();
        }
        assert!(run(&store, &cat, &srv, &state).await.is_err());
        assert_eq!(srv.lists.lock().unwrap().len(), 4);
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn a_listing_that_lost_most_playlists_is_not_believed() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        for n in ["A1", "A2", "A3", "A4"] {
            store.create(n).await.unwrap();
        }
        run(&store, &cat, &srv, &state).await.unwrap();
        srv.lists.lock().unwrap().truncate(1);
        assert!(run(&store, &cat, &srv, &state).await.is_err());
        for n in ["A1", "A2", "A3", "A4"] {
            assert!(store.entries(n).await.is_ok(), "{n} must survive a server that lost its playlists");
        }
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn copies_are_made_a_few_per_pass() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        for i in 0..COPIES_PER_PASS + 3 {
            store.create(&format!("P{i:02}")).await.unwrap();
        }
        run(&store, &cat, &srv, &state).await.unwrap();
        assert_eq!(srv.lists.lock().unwrap().len(), COPIES_PER_PASS);
        run(&store, &cat, &srv, &state).await.unwrap();
        assert_eq!(srv.lists.lock().unwrap().len(), COPIES_PER_PASS + 3);
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn another_account_holds_what_is_shared_with_it_and_nothing_else() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        let elva = Kind::User { source: "srv".into(), user: "elva".into() };
        store.create("Gym").await.unwrap();
        store.set_entries("Gym", &lines(&["A/01.mp3"])).await.unwrap();
        state.put_target(&Target { playlist: "Gym".into(), kind: elva.clone(), copy: None }).unwrap();
        // Her own playlists: one of the same name, one other. Neither comes in, nor is merged.
        srv.create_playlist("elva", "Gym", &lines(&["s4"])).await.unwrap();
        srv.create_playlist("elva", "Hers", &lines(&["s3"])).await.unwrap();
        let sync = || sync_server(&store, cat.clone(), &srv, &state, "srv", "elva", false, Verify::None);
        sync().await.unwrap();
        sync().await.unwrap();
        assert!(store.entries("Hers").await.is_err(), "her own playlist stays hers");
        assert_eq!(store.entries("Gym").await.unwrap(), lines(&["A/01.mp3"]), "not merged with hers");
        let copies: Vec<Vec<String>> = srv.lists.lock().unwrap().iter().filter(|p| p.1 == "Gym").map(|p| p.2.clone()).collect();
        assert_eq!(copies.len(), 2, "hers and the shared copy");
        // Her edit to the shared copy comes back.
        let shared_id = state.links("srv", &AccountId::from_raw("elva")).unwrap()[0].remote.clone();
        srv.lists.lock().unwrap().iter_mut().find(|p| p.0 == shared_id).unwrap().2.push("s2".into());
        srv.lists.lock().unwrap().iter_mut().find(|p| p.0 == shared_id).unwrap().3 += 1;
        sync().await.unwrap();
        assert_eq!(store.entries("Gym").await.unwrap(), lines(&["A/01.mp3", "A/02.mp3"]));
        // She takes it out of her account: out for her only; the playlist stays, and it stays out for her.
        srv.delete_playlist(&shared_id).await.unwrap();
        sync().await.unwrap();
        assert!(store.entries("Gym").await.is_ok());
        assert_eq!(state.left_by("Gym").unwrap(), vec![("srv".to_string(), "elva".to_string())]);
        assert!(!state.targets().unwrap().iter().any(|t| t.kind == elva));
        // Deleted in Cratarr: her copy goes too.
        state.clear_left("Gym").unwrap();
        state.put_target(&Target { playlist: "Gym".into(), kind: elva.clone(), copy: None }).unwrap();
        sync().await.unwrap();
        assert_eq!(srv.lists.lock().unwrap().iter().filter(|p| p.1 == "Gym").count(), 2);
        store.delete("Gym").await.unwrap();
        sync().await.unwrap();
        assert_eq!(srv.names(), lines(&["Gym", "Hers"]), "only her own are left");
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn an_edit_wins_over_a_deletion_on_the_other_side() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        let sync = || run(&store, &cat, &srv, &state);
        store.create("Chill").await.unwrap();
        store.set_entries("Chill", &lines(&["A/01.mp3"])).await.unwrap();
        sync().await.unwrap();
        // Deleted in Finamp, edited here: made again there, with the edit.
        let id = srv.lists.lock().unwrap()[0].0.clone();
        srv.delete_playlist(&id).await.unwrap();
        store.set_entries("Chill", &lines(&["A/01.mp3", "A/02.mp3"])).await.unwrap();
        sync().await.unwrap();
        assert_eq!(srv.items("Chill"), lines(&["s1", "s2"]));
        assert_eq!(store.entries("Chill").await.unwrap(), lines(&["A/01.mp3", "A/02.mp3"]));
        // Deleted here, edited in Finamp: back here as Finamp has it, with its links.
        let shared = Target { playlist: "Chill".into(), kind: Kind::Shared, copy: None };
        state.put_target(&shared).unwrap();
        store.delete("Chill").await.unwrap();
        state.retire_target("Chill", &Kind::Shared).unwrap();
        srv.edit("Chill", |v| v.push("s3".into()));
        sync().await.unwrap();
        assert_eq!(store.entries("Chill").await.unwrap(), lines(&["A/01.mp3", "A/02.mp3", "A/03.mp3"]));
        assert!(state.targets().unwrap().contains(&shared), "its Shared link is back too");
        sync().await.unwrap();
        assert_eq!(srv.items("Chill"), lines(&["s1", "s2", "s3"]));
        // Deleted on one side with nothing changed on the other: deleted on both.
        store.delete("Chill").await.unwrap();
        sync().await.unwrap();
        assert!(srv.lists.lock().unwrap().is_empty());
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn a_name_that_cannot_be_used_here_is_made_free_and_both_sides_agree() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        let sync = || run(&store, &cat, &srv, &state);
        // A playlist here not linked to this account, and Finamp playlists of its name, twice, and a name no file
        // can have.
        store.create("Chill").await.unwrap();
        let other = Target { playlist: "Chill".into(), kind: Kind::Shared, copy: None };
        state.put_target(&other).unwrap();
        srv.create_playlist("me", "Chill", &lines(&["s1"])).await.unwrap();
        srv.create_playlist("me", "Chill", &lines(&["s2"])).await.unwrap();
        srv.create_playlist("me", "AC/DC?", &lines(&["s3"])).await.unwrap();
        sync_server(&store, cat.clone(), &srv, &state, "srv", "me", true, Verify::None).await.unwrap();
        sync_server(&store, cat.clone(), &srv, &state, "srv", "me", true, Verify::None).await.unwrap();
        assert_eq!(store.entries("Chill").await.unwrap(), Vec::<String>::new(), "the one here is untouched");
        assert_eq!(store.entries("Chill 2").await.unwrap(), lines(&["A/01.mp3"]));
        assert_eq!(store.entries("Chill 3").await.unwrap(), lines(&["A/02.mp3"]));
        assert_eq!(store.entries("AC-DC-").await.unwrap(), lines(&["A/03.mp3"]));
        // The server copies took the names here.
        assert_eq!(srv.names(), lines(&["AC-DC-", "Chill 2", "Chill 3"]));
        sync().await.unwrap();
        assert_eq!(srv.names(), lines(&["AC-DC-", "Chill 2", "Chill 3"]), "settled");
        // Renamed in Finamp to a name taken here: the file gets the nearest free one, the server copy follows.
        let id = srv.lists.lock().unwrap().iter().find(|p| p.1 == "AC-DC-").unwrap().0.clone();
        srv.rename_in_finamp(&id, "Chill 2");
        sync().await.unwrap();
        sync().await.unwrap();
        assert_eq!(store.entries("Chill 4").await.unwrap(), lines(&["A/03.mp3"]));
        assert_eq!(srv.names(), lines(&["Chill 2", "Chill 3", "Chill 4"]));
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn renamed_on_both_sides_the_servers_name_leads() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        store.create("Chill").await.unwrap();
        let sync = || run(&store, &cat, &srv, &state);
        sync().await.unwrap();
        srv.rename_in_finamp("p1", "Calm");
        state.rename("Chill", "Quiet").unwrap();
        store.rename("Chill", "Quiet").await.unwrap();
        sync().await.unwrap();
        sync().await.unwrap();
        assert_eq!(srv.names(), lines(&["Calm"]));
        assert!(store.entries("Calm").await.is_ok());
        assert!(store.entries("Quiet").await.is_err());
        assert_eq!(store.view(None).await.unwrap().len(), 1, "no stray playlist from a renamed copy's old id");
        std::fs::remove_dir_all(&d).ok();
    }

    /// PK8 with UG3's link half (the ruling, DC1b.6), with the stand-in: a link is kept by the playlist's id; each pass
    /// reads the playlist's name now from it, so a rename made in Cratarr is carried to the server's copy (same copy, its new name),
    /// and one made on the server comes back here, the link by the same id. Never a link kept by a name, nor lost by a rename. Red
    /// first: the rows keep the name (sync_state's `links` and `targets`, by name).
    #[tokio::test]
    async fn a_link_is_kept_by_the_playlists_id_and_a_rename_carries_it() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        state.key_by(store.keys());
        store.create("Evening").await.unwrap();
        store.set_entries("Evening", &lines(&["A/01.mp3", "A/02.mp3"])).await.unwrap();
        let evening = store.key("Evening").as_str().to_string();
        let sync = || run(&store, &cat, &srv, &state);
        sync().await.unwrap();
        assert_eq!(srv.names(), lines(&["Evening"]), "its copy, by its name");
        assert_eq!((state.target_keys_for_tests(), state.link_keys_for_tests()), (vec![evening.clone()], vec![evening.clone()]), "kept by its id");

        // Renamed in Cratarr (nothing told to the sync: its rows keep the id): the server's copy follows, the same copy.
        store.rename("Evening", "Dusk").await.unwrap();
        sync().await.unwrap();
        assert_eq!(srv.names(), lines(&["Dusk"]), "the server's copy renamed");
        // The same copy, renamed, not a second one made (this stand-in's rename answers the copy's new id, as some servers do).
        let copy = srv.lists.lock().unwrap().iter().map(|p| p.0.clone()).collect::<Vec<_>>();
        assert_eq!(copy, vec!["p1r".to_string()], "the same copy, renamed");
        assert_eq!(srv.items("Dusk"), lines(&["s1", "s2"]));
        assert_eq!(state.targets().unwrap().iter().map(|t| t.playlist.clone()).collect::<Vec<_>>(), vec!["Dusk".to_string()], "read by its name now");
        assert_eq!((state.target_keys_for_tests(), state.link_keys_for_tests()), (vec![evening.clone()], vec![evening.clone()]), "still by its id");

        // Renamed on the server: the playlist here follows, the link by the same id.
        srv.rename_in_finamp(&copy[0], "Night");
        sync().await.unwrap();
        assert!(store.entries("Night").await.is_ok() && store.entries("Dusk").await.is_err(), "renamed here");
        assert_eq!(store.key("Night").as_str(), evening, "the same playlist");
        assert_eq!((state.target_keys_for_tests(), state.link_keys_for_tests()), (vec![evening.clone()], vec![evening]), "still by its id");
        sync().await.unwrap();
        assert_eq!(srv.names(), lines(&["Night"]));
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn a_track_whose_file_is_away_is_no_removal() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        store.create("Chill").await.unwrap();
        store.set_entries("Chill", &lines(&["A/01.mp3", "A/02.mp3", "A/03.mp3"])).await.unwrap();
        let sync = || run(&store, &cat, &srv, &state);
        sync().await.unwrap();
        // A/02's file is away (an unmounted folder), and meanwhile a track is added in Finamp.
        std::fs::remove_file(d.join("A/02.mp3")).unwrap();
        cat.walk_all();
        srv.edit("Chill", |v| v.push("s4".into()));
        sync().await.unwrap();
        assert_eq!(srv.items("Chill"), lines(&["s1", "s2", "s3", "s4"]), "the server keeps it");
        assert_eq!(store.entries("Chill").await.unwrap(), lines(&["A/01.mp3", "A/02.mp3", "A/03.mp3", "A/04.mp3"]), "its line stays");
        // Its missing line taken out here (Repair, say): a real removal, also on the server.
        std::fs::remove_file(d.join("A/02.mp3")).ok();
        store.set_entries("Chill", &lines(&["A/01.mp3", "A/03.mp3", "A/04.mp3"])).await.unwrap();
        sync().await.unwrap();
        assert_eq!(srv.items("Chill"), lines(&["s1", "s3", "s4"]));
        // Its file back and added again here: once the server's item is linked again, it goes back there too.
        std::fs::write(d.join("A/02.mp3"), "track 2").unwrap();
        cat.walk_all();
        store.set_entries("Chill", &lines(&["A/01.mp3", "A/02.mp3", "A/03.mp3", "A/04.mp3"])).await.unwrap();
        sync().await.unwrap();
        assert_eq!(srv.items("Chill"), lines(&["s1", "s3", "s4"]), "not linked yet: nothing to send");
        cat.file().write_blocking(|cat_tx| cat.record_links(cat_tx, "srv", "lib", &[("s2".to_string(), 0, "A/02.mp3".to_string())], 3)).unwrap();
        sync().await.unwrap();
        assert_eq!(srv.items("Chill"), lines(&["s1", "s2", "s3", "s4"]));
        let before = srv.lists.lock().unwrap()[0].3;
        sync().await.unwrap();
        sync().await.unwrap();
        assert_eq!(srv.lists.lock().unwrap()[0].3, before, "settled");
        assert_eq!(store.entries("Chill").await.unwrap(), lines(&["A/01.mp3", "A/02.mp3", "A/03.mp3", "A/04.mp3"]));
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn an_away_file_that_comes_back_is_no_change() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        store.create("Chill").await.unwrap();
        store.set_entries("Chill", &lines(&["A/01.mp3", "A/02.mp3"])).await.unwrap();
        let sync = || run(&store, &cat, &srv, &state);
        sync().await.unwrap();
        std::fs::remove_file(d.join("A/02.mp3")).unwrap();
        cat.walk_all();
        sync().await.unwrap();
        // Back, and linked again on the next listing.
        std::fs::write(d.join("A/02.mp3"), "track 2").unwrap();
        cat.walk_all();
        sync().await.unwrap();
        cat.file().write_blocking(|cat_tx| cat.record_links(cat_tx, "srv", "lib", &[("s2".to_string(), 0, "A/02.mp3".to_string())], 3)).unwrap();
        sync().await.unwrap();
        sync().await.unwrap();
        assert_eq!(srv.items("Chill"), lines(&["s1", "s2"]));
        assert_eq!(store.entries("Chill").await.unwrap(), lines(&["A/01.mp3", "A/02.mp3"]));
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn one_playlists_problem_does_not_hold_up_the_others() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        for n in ["A1", "A2"] {
            store.create(n).await.unwrap();
        }
        run(&store, &cat, &srv, &state).await.unwrap();
        let a1 = srv.lists.lock().unwrap().iter().find(|p| p.1 == "A1").unwrap().0.clone();
        srv.refuse.lock().unwrap().push(a1);
        store.set_entries("A1", &lines(&["A/01.mp3"])).await.unwrap();
        store.set_entries("A2", &lines(&["A/02.mp3"])).await.unwrap();
        let undone = sync_server(&store, cat.clone(), &srv, &state, "srv", "me", true, Verify::None).await.unwrap();
        assert_eq!(undone.keys().collect::<Vec<_>>(), vec!["A1"]);
        assert_eq!(srv.items("A2"), lines(&["s2"]));
        // Tried again next pass.
        srv.refuse.lock().unwrap().clear();
        run(&store, &cat, &srv, &state).await.unwrap();
        assert_eq!(srv.items("A1"), lines(&["s1"]));
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn a_change_the_server_did_not_stamp_is_found_when_verifying() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        store.create("Chill").await.unwrap();
        store.set_entries("Chill", &lines(&["A/01.mp3", "A/02.mp3"])).await.unwrap();
        run(&store, &cat, &srv, &state).await.unwrap();
        run(&store, &cat, &srv, &state).await.unwrap();
        srv.edit_quietly("Chill", |v| v.reverse());
        run(&store, &cat, &srv, &state).await.unwrap();
        assert_eq!(store.entries("Chill").await.unwrap(), lines(&["A/01.mp3", "A/02.mp3"]), "not seen without a stamp");
        sync_server(&store, cat.clone(), &srv, &state, "srv", "me", true, Verify::All).await.unwrap();
        assert_eq!(store.entries("Chill").await.unwrap(), lines(&["A/02.mp3", "A/01.mp3"]));
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn reordered_on_both_sides_the_servers_order_leads_and_both_additions_stay() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        store.create("Chill").await.unwrap();
        store.set_entries("Chill", &lines(&["A/01.mp3", "A/02.mp3", "A/03.mp3"])).await.unwrap();
        let sync = || run(&store, &cat, &srv, &state);
        sync().await.unwrap();
        // Both reordered in one pass, and each added a track.
        srv.edit("Chill", |v| *v = vec!["s3".into(), "s2".into(), "s1".into(), "s4".into()]);
        store.set_entries("Chill", &lines(&["A/02.mp3", "A/01.mp3", "A/03.mp3", "gone/x.mp3"])).await.unwrap();
        sync().await.unwrap();
        sync().await.unwrap();
        assert_eq!(srv.items("Chill"), lines(&["s3", "s2", "s1", "s4"]));
        let file = store.entries("Chill").await.unwrap();
        assert_eq!(file.iter().filter(|l| l.starts_with("A/")).cloned().collect::<Vec<_>>(), lines(&["A/03.mp3", "A/02.mp3", "A/01.mp3", "A/04.mp3"]));
        assert!(file.contains(&"gone/x.mp3".to_string()), "the addition here stays");
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn an_incoming_track_stays_in_a_synced_playlist() {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("cratarr-sync-inc-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        let (m, inc) = (root.join("Music"), root.join("lidarr-music"));
        std::fs::create_dir_all(m.join("A")).unwrap();
        std::fs::create_dir_all(inc.join("X")).unwrap();
        std::fs::write(m.join("A/01.mp3"), "a").unwrap();
        std::fs::write(inc.join("X/01.flac"), "x").unwrap();
        let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![m.clone(), inc.clone()]).unwrap());
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.record_links(cat_tx, "srv", "lib", &[("s1".to_string(), 0, "A/01.mp3".to_string()), ("i1".to_string(), 1, "X/01.flac".to_string())], 1))
            .unwrap();
        let store = crate::playlists::new(&m);
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        // Made in Finamp with an Incoming track: it comes in as a line beside Music, and stays on both sides.
        srv.create_playlist("me", "Mix", &lines(&["s1", "i1"])).await.unwrap();
        state.put_target(&Target { playlist: "Other".into(), kind: me(), copy: None }).unwrap();
        for _ in 0..3 {
            sync_server(&store, cat.clone(), &srv, &state, "srv", "me", true, Verify::All).await.unwrap();
        }
        assert_eq!(store.entries("Mix").await.unwrap(), lines(&["A/01.mp3", "../lidarr-music/X/01.flac"]));
        assert_eq!(srv.items("Mix"), lines(&["s1", "i1"]));
        std::fs::remove_dir_all(&root).ok();
    }

    #[tokio::test]
    async fn a_moved_file_the_server_has_not_linked_yet_stays_in_the_playlist() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        store.create("Chill").await.unwrap();
        store.set_entries("Chill", &lines(&["A/01.mp3", "A/02.mp3", "A/03.mp3"])).await.unwrap();
        let sync = || run(&store, &cat, &srv, &state);
        sync().await.unwrap();
        assert_eq!(srv.items("Chill"), lines(&["s1", "s2", "s3"]));

        // A/02's server item is gone (its file moved) and the server's new item is not linked yet.
        let keep: Vec<(String, i64, String)> = [1, 3, 4].iter().map(|i| (format!("s{i}"), 0, format!("A/0{i}.mp3"))).collect();
        cat.file().write_blocking(|cat_tx| cat.record_links(cat_tx, "srv", "lib", &keep, 2)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.forget_unseen(cat_tx, "srv", "lib", 2)).unwrap();
        srv.edit("Chill", |v| v.retain(|s| s != "s2"));
        sync().await.unwrap();
        assert_eq!(store.entries("Chill").await.unwrap(), lines(&["A/01.mp3", "A/02.mp3", "A/03.mp3"]));

        // Linked again under its new server item: the server gets it back.
        cat.file().write_blocking(|cat_tx| cat.record_links(cat_tx, "srv", "lib", &[("s2b".to_string(), 0, "A/02.mp3".to_string())], 3)).unwrap();
        sync().await.unwrap();
        sync().await.unwrap();
        assert_eq!(srv.items("Chill"), lines(&["s1", "s2b", "s3"]));
        assert_eq!(store.entries("Chill").await.unwrap(), lines(&["A/01.mp3", "A/02.mp3", "A/03.mp3"]));

        // Taken out in Finamp while linked: a real removal, followed here.
        srv.edit("Chill", |v| v.retain(|s| s != "s3"));
        sync().await.unwrap();
        assert_eq!(store.entries("Chill").await.unwrap(), lines(&["A/01.mp3", "A/02.mp3"]));
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn a_line_on_another_copy_stays_through_a_sync() {
        let (d, cat, store) = library();
        // The first track's other copy, in a library beside Music, and a playlist that names it there.
        let other = d.with_file_name(format!("{}-other", d.file_name().unwrap().to_string_lossy()));
        std::fs::create_dir_all(other.join("A")).unwrap();
        std::fs::write(other.join("A/01.mp3"), "track 1").unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, vec![d.clone(), other.clone()])).unwrap();
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        cat.give_track_for_tests(cratarr_domain::ids::FolderKey::of_row(1), "A/01.mp3", cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/01.mp3").unwrap());
        let there = format!("../{}/A/01.mp3", other.file_name().unwrap().to_string_lossy());
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        store.create("Chill").await.unwrap();
        store.set_entries("Chill", &lines(&[there.as_str(), "A/02.mp3"])).await.unwrap();
        let sync = || run(&store, &cat, &srv, &state);
        sync().await.unwrap();
        assert_eq!(srv.items("Chill"), lines(&["s1", "s2"]), "one track, whichever copy the line names");
        // Added on the server: the list is written here, and the line that was there stays as it was.
        srv.edit("Chill", |v| v.push("s3".into()));
        sync().await.unwrap();
        assert_eq!(store.entries("Chill").await.unwrap(), lines(&[there.as_str(), "A/02.mp3", "A/03.mp3"]));
        std::fs::remove_dir_all(&d).ok();
        std::fs::remove_dir_all(&other).ok();
    }

    #[tokio::test]
    async fn after_a_new_catalogue_both_sides_are_merged_and_nothing_is_taken_out() {
        let (d, cat, store) = library();
        let (srv, state) = (Fake::default(), SyncState::open(None).unwrap());
        store.create("Chill").await.unwrap();
        store.set_entries("Chill", &lines(&["A/01.mp3", "A/02.mp3"])).await.unwrap();
        let sync = || run(&store, &cat, &srv, &state);
        sync().await.unwrap();
        // The agreed list is forgotten (its ids were another catalogue's); meanwhile each side changed.
        assert_eq!(state.forget_baselines().unwrap(), 1);
        srv.edit("Chill", |v| v.push("s3".into()));
        store.set_entries("Chill", &lines(&["A/01.mp3", "A/02.mp3", "A/04.mp3"])).await.unwrap();
        sync().await.unwrap();
        sync().await.unwrap();
        let mut file = store.entries("Chill").await.unwrap();
        file.sort();
        assert_eq!(file, lines(&["A/01.mp3", "A/02.mp3", "A/03.mp3", "A/04.mp3"]));
        let mut server = srv.items("Chill");
        server.sort();
        assert_eq!(server, lines(&["s1", "s2", "s3", "s4"]));
        std::fs::remove_dir_all(&d).ok();
    }
}
