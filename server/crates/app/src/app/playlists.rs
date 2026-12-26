//! Playlists (decision 0011): the Music folder's playlist files, edits and repairs, Play, and telling the servers
//! about changes. The crates are over this service (`crates`, SP3-U): it keeps their stores, the favourites heard, and the
//! journal with the Undo of every change, the playlists' and the crates' alike.

#[cfg(test)]
use cratarr_domain::ids::{AccountId, PlaylistId, PlaylistKey};
#[cfg(any(test, feature = "test-utils"))]
use std::path::PathBuf;
#[cfg(any(test, feature = "test-utils"))]
use std::sync::Arc;

#[cfg(any(test, feature = "test-utils"))]
use anyhow::Result;

#[cfg(any(test, feature = "test-utils"))]
use cratarr_core::app::error::ToggleError;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_base::app::library::Library;
#[cfg(test)]
use cratarr_store::journal::{fingerprint, TextChange};
#[cfg(any(test, feature = "test-utils"))]
use cratarr_store::journal::{Change, Journal};

/// The playlist service over an empty Music folder of its own, no servers, the journal and the crates in memory: for the
/// tests here and the crates' (`crates::undo_tests`).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;
    use cratarr_playlists::app::playlists::PlaylistService;
    use cratarr_playlists::app::playlists::testing::stores_for_tests;
    use crate::app::app_serve::AppServe;
    use cratarr_analyses::analyses_catalogue::AnalysesCatalogue;

    /// The service over an empty Music folder of its own, no servers, the journal and the crates in memory.
    pub async fn service() -> (PathBuf, PlaylistService) {
        service_with(None).await
    }

    /// `service`, with Cratarr's own library as `main` hands it.
    pub async fn service_with(served: Option<Arc<cratarr_served::serve::Serve>>) -> (PathBuf, PlaylistService) {
        service_in(served, None).await
    }

    /// `service_with`, Cratarr's own files kept in `data`; none: in memory.
    pub async fn service_in(served: Option<Arc<cratarr_served::serve::Serve>>, data: Option<String>) -> (PathBuf, PlaylistService) {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let d = std::env::temp_dir().join(format!("cratarr-undo-{}-{n}", std::process::id()));
        // A Music folder of its own, with the playlist folder 0.15 kept its playlists in (decision 0014).
        std::fs::create_dir_all(d.join(cratarr_playlists::playlists::PLAYLIST_DIR)).unwrap();
        let db = served.as_ref().map(|s| s.userdata.clone()).unwrap_or_else(|| Arc::new(cratarr_store::userdata::UserData::open(None).unwrap()));
        let catalogue = served.as_ref().map_or_else(|| cratarr_discography::discography_catalogue::open_steps::testing::open_as_top(None), |s| s.catalogue().clone());
        let lib = Library::new(data, Some(d.to_string_lossy().into_owned()), Vec::new(), Default::default(), None, db, served.as_ref().map(|s| s.library.clone()), catalogue, || Ok(false), cratarr_base::source::none_of_its_own()).await.unwrap();
        // As `App::new` and `main` wire them: the library's own library and its catalogue are the server's (G3: what the facts read is the
        // server handed them, never a catalogue beside it).
        if let Some(s) = &served {
            // Its library checked once, as a start checks it: the crates' facts wait for that (they would credit no one before it).
            let s = s.clone();
            tokio::task::spawn_blocking(move || s.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests()))).await.unwrap().unwrap();
            // Its facts stated: none, as its library holds no file (OWN-1: building them is the top's; reading them, analyses').
            lib.catalogue().facts_given_for_tests(Vec::new());
        }
        let journal = Arc::new(Journal::open(None).unwrap());
        let state = cratarr_playlists::sync_state::SyncState::open(None).unwrap();
        let sync = Arc::new(cratarr_playlists::app::sync::SyncService::new(lib.clone(), stores_for_tests(&lib, served.as_ref().map(|s| s.accounts.users.clone())).await, state, journal.clone()));
        (d.join(cratarr_playlists::playlists::PLAYLIST_DIR), PlaylistService::new(lib, sync, journal, served.as_deref().map(crate::app::app_served::open_library)))
    }

    pub fn refused<T: std::fmt::Debug>(r: Result<T, ToggleError>) -> String {
        match r {
            Err(ToggleError::Refused(m)) => m,
            other => panic!("not refused: {other:?}"),
        }
    }

    /// The change `token` names, put back by the playlists' part of the one Undo (`reverse_playlists`) as the top's Undo asks it
    /// (`App::undo_change`, whose tests hold the token's own rules): the change that redoes it.
    pub async fn reverse_kept(s: &PlaylistService, token: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<Change, ToggleError> {
        let (change, _, account) = s.journal.change(token[1..].parse().unwrap()).unwrap().expect("a kept change");
        s.reverse_playlists(change, account.as_deref(), acting).await
    }

    /// Cratarr's own library with these users (every right of the Users panel) beside its administrator `root`, for a service that
    /// asks who acts: each user's playlists are their own store's, not the first administrator's.
    pub fn served_with(users: &[&str]) -> Arc<cratarr_served::serve::Serve> {
        let serve = cratarr_served::serve::Serve::open(None, &|_| None).unwrap();
        serve.accounts.users.from_directory("root", true, None).unwrap();
        for u in users {
            serve.accounts.users.from_directory(u, false, None).unwrap();
        }
        serve
    }

    /// `f` as `user`, signed in.
    pub async fn as_user<F: std::future::Future>(user: &str, f: F) -> F::Output {
        // Who acts is handed to each call (A2); the scope only says whose the test is.
        let _ = user;
        f.await
    }

    /// The lines, as owned strings.
    pub fn lines(v: &[&str]) -> Vec<String> {
        v.iter().map(|l| l.to_string()).collect()
    }
}

/// A playlist's coming and going told to the server of its own library (decision 0087's hook), over the stores a test's
/// library is given ([`testing::stores_for_tests`]).
#[cfg(test)]
mod hook_tests {
    use super::*;
    use cratarr_base::app::base_data::BaseData;
    use cratarr_playlists::app::playlists_data::PlaylistsData;

    /// G3's end (decision 0087's hook, no locator): two servers in one process, each with an account of its own (ann on A, bob on
    /// B); the thread names B. A playlist made in A's library is logged in A's change log, and B's has nothing; once shared, its
    /// delete is told gone to A's ann, and B's bob hears nothing. RED before: the hook was the process's (`playlists::on_named`,
    /// set by `serve::set_instance`), logging in the server the thread named.
    #[tokio::test]
    async fn a_playlists_coming_and_going_is_logged_by_its_own_server() {
        use cratarr_index::change_log::{ChangeKind, Since};
        let server = |account: &str| {
            let s = cratarr_served::serve::Serve::open(None, &|_| None).unwrap();
            s.accounts.users.from_directory(account, false, None).unwrap();
            s
        };
        let (a, b) = (server("ann"), server("bob"));
        let d = std::env::temp_dir().join(format!("cratarr-g3-hook-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(d.join(cratarr_playlists::playlists::PLAYLIST_DIR)).unwrap();
        let lib = Library::new(None, Some(d.to_string_lossy().into_owned()), Vec::new(), Default::default(), None, a.userdata.clone(), Some(a.library.clone()), a.catalogue().clone(), || Ok(false), cratarr_base::source::none_of_its_own())
            .await
            .unwrap();
        let store = cratarr_playlists::app::playlists::testing::stores_for_tests(&lib, Some(a.accounts.users.clone())).await.store().unwrap();
        let rev = |s: &cratarr_served::serve::Serve| match s.userdata.changes_since(Some(0), &AccountId::from_raw(""), "", &[ChangeKind::Playlist], 1).unwrap() {
            Since::Changes { rev, .. } | Since::Reset { rev } => rev,
        };
        let heard = |s: &cratarr_served::serve::Serve, account: &str, since: i64| match s.userdata.changes_since(Some(since), &AccountId::from_raw(account) /* I2: base next */, "", &[ChangeKind::Playlist], 100).unwrap() {
            Since::Changes { changes, .. } => changes.len(),
            Since::Reset { .. } => 0,
        };
        let (a0, b0) = (rev(&a), rev(&b));
        store.create("Gym").await.unwrap();
        let (a1, b1) = (rev(&a), rev(&b));
        let gym = store.key("Gym");
        a.userdata.file().write_blocking(|ud_tx| a.userdata.set_playlist_shared(ud_tx, &gym, true)).unwrap();
        let a2 = rev(&a);
        store.delete("Gym").await.unwrap();
        let (ann, bob) = (heard(&a, "ann", a2), heard(&b, "bob", b1));
        std::fs::remove_dir_all(&d).ok();
        assert!(a1 > a0, "made: logged in A's change log ({a0} -> {a1})");
        assert_eq!(b1, b0, "made: nothing in B's");
        assert!(ann > 0, "deleted while shared: told gone to A's ann");
        assert_eq!(bob, 0, "deleted: B's bob hears nothing");
    }
}

#[cfg(test)]
mod undo_tests {
    use super::*;
    use super::testing::{as_user, lines, refused, reverse_kept, served_with, service, service_with};
    use cratarr_playlists::app::playlists_data::PlaylistsData;

    /// A service reads the library it was made with, not a global one (the audit, 0.10): two in one process, each
    /// with its own, do not see each other's.
    #[tokio::test]
    async fn a_service_reads_its_own_library_and_not_another() {
        let open = || cratarr_served::serve::Serve::open(None, &|_| None).unwrap();
        let (one, other) = (open(), open());
        let (d1, s1) = service_with(Some(one.clone())).await;
        let (d2, s2) = service_with(Some(other)).await;
        s1.create("Chill", &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let chill = s1.id_of_name("Chill", &cratarr_domain::serve::who::Acting::Cratarr).unwrap();
        one.userdata.file().write_blocking(|ud_tx| one.userdata.set_playlist_shared(ud_tx, &PlaylistKey::Id(PlaylistId::from_raw(chill.clone())), true)).unwrap();
        let (d3, none) = service().await;
        assert!(s1.shared_keys().contains(&chill), "shared in its own library");
        assert!(s2.shared_keys().is_empty(), "the other library shares nothing");
        assert!(none.shared_keys().is_empty(), "nor does a service without one");
        for d in [d1, d2, d3] {
            std::fs::remove_dir_all(&d).ok();
        }
    }

    #[tokio::test]
    async fn each_account_has_its_own_playlists() {
        let (d, s) = service().await;
        let ann = s.stores().store_for(Some("ann")).unwrap();
        assert!(ann.view(None).await.unwrap().is_empty(), "none until her first");
        ann.create("Chill").await.unwrap();
        ann.replace_entries_if("Chill", &[], &["A/1.mp3".to_string()]).await.unwrap();
        assert_eq!(ann.entries("Chill").await.unwrap(), ["A/1.mp3"], "Music-relative, as everyone's");
        // The first administrator's are as they were: hers is not among them, and one of the same name is another.
        s.create("Chill", &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let shown: Vec<(String, bool)> = s.view(None, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().into_iter().map(|p| (p.name, p.mine)).collect();
        assert_eq!(shown, [("Chill".to_string(), true)]);
        assert!(s.entries("Chill", &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().is_empty());
        // Ids tell them apart everywhere (decision 0101); Cratarr's own work covers every account's.
        let top = s.stores().store_for(None).unwrap();
        let (mine, hers) = (top.key("Chill").as_str().to_string(), ann.key("Chill").as_str().to_string());
        assert!(mine != hers && cratarr_domain::userdata::playlists::is_id(&mine) && cratarr_domain::userdata::playlists::is_id(&hers));
        let all: Vec<String> = s.stores().all_stores().iter().map(|st| st.key("Chill").as_str().to_string()).collect();
        assert_eq!(all, [mine.clone(), hers.clone()]);
        // Another's, not shared, is as if there were none, by its id or by name; and it is never another's to change.
        assert!(matches!(s.reach(&hers, &cratarr_domain::serve::who::Acting::Cratarr), Err(ToggleError::UnknownPlaylist)));
        assert!(matches!(s.reach("ann/Chill", &cratarr_domain::serve::who::Acting::Cratarr), Err(ToggleError::UnknownPlaylist)));
        assert!(matches!(s.set_shared(&hers, true, &cratarr_domain::serve::who::Acting::Cratarr), Err(ToggleError::UnknownPlaylist)));
        assert_eq!(s.reach(&mine, &cratarr_domain::serve::who::Acting::Cratarr).unwrap().name, "Chill", "one's own by its id");
        std::fs::remove_dir_all(d.parent().unwrap()).ok();
    }

    /// An edit and a new playlist put back, and each put back again by the change its Undo answers (its redo, a change of its own).
    /// That an Undo happens once, by its token, is the top's (`App::undo_change`).
    #[tokio::test]
    async fn an_edit_and_a_new_playlist_are_put_back_and_redone() {
        let (d, s) = service().await;
        let lines = |v: &[&str]| v.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        let store = s.stores().store_for(None).unwrap();
        let read = |n: &'static str| {
            let store = store.clone();
            async move { store.text(n).await }
        };
        let made = s.create_with("Chill", &lines(&["A/1.mp3", "A/2.mp3"]), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().unwrap();
        let edited = s.edit("Chill", &lines(&["A/1.mp3", "A/2.mp3"]), &lines(&["A/2.mp3"]), &[], &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().unwrap();
        assert_eq!(read("Chill").await.as_deref(), Some("A/2.mp3\n"));

        let redo = reverse_kept(&s, &edited, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(read("Chill").await.as_deref(), Some("A/1.mp3\nA/2.mp3\n"), "the edit undone");
        let again = s.reverse_playlists(redo, None, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(read("Chill").await.as_deref(), Some("A/2.mp3\n"), "redone, as a change of its own");
        s.reverse_playlists(again, None, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(read("Chill").await.as_deref(), Some("A/1.mp3\nA/2.mp3\n"), "and the redo undone");

        let unmade = reverse_kept(&s, &made, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(read("Chill").await, None, "the new playlist set aside");
        s.reverse_playlists(unmade, None, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(read("Chill").await.as_deref(), Some("A/1.mp3\nA/2.mp3\n"), "and back");
        std::fs::remove_dir_all(&d).ok();
    }

    /// TK5 (T-DC1b-1): a membership tick answers its Undo, journaled as the playlist's lines, and Undo puts the lines back exactly
    /// (order, repeats), with a Redo. Red first: `set_entry` keeps nothing (pl.rs:1139-1152).
    #[tokio::test]
    async fn a_membership_tick_answers_its_undo() {
        let serve = served_with(&["alice"]);
        let (d, s) = service_with(Some(serve.clone())).await;
        as_user("alice", async {
            s.create("Late", &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap();
            let late = s.id_of_name("Late", &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).unwrap();
            let store = s.stores().store_for(Some("alice")).unwrap();
            let ticked = s.set_entry(&late, "A/1.mp3", Some(true), &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap().expect("a tick answers its Undo");
            assert_eq!(store.entries("Late").await.unwrap(), ["A/1.mp3"]);
            assert!(matches!(s.journal.change(ticked[1..].parse().unwrap()).unwrap(), Some((Change::Texts { .. }, false, Some(_)))), "journaled as Texts");
            let redo = reverse_kept(&s, &ticked, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap();
            assert!(store.entries("Late").await.unwrap().is_empty(), "the tick undone");
            s.reverse_playlists(redo, Some("alice"), &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap();
            assert_eq!(store.entries("Late").await.unwrap(), ["A/1.mp3"], "and redone");
            // An untick of a track held twice: both lines go in one change, and its Undo puts both back at their places.
            assert!(store.set_entries_if("Late", &lines(&["A/1.mp3"]), &lines(&["A/1.mp3", "B/2.mp3", "A/1.mp3"])).await.unwrap());
            let unticked = s.set_entry(&late, "A/1.mp3", Some(false), &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap().expect("an untick answers its Undo");
            assert_eq!(store.entries("Late").await.unwrap(), ["B/2.mp3"]);
            reverse_kept(&s, &unticked, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap();
            assert_eq!(store.entries("Late").await.unwrap(), ["A/1.mp3", "B/2.mp3", "A/1.mp3"], "back exactly, repeats and order");
            // Nothing changed, nothing to undo.
            assert_eq!(s.set_entry(&late, "B/2.mp3", Some(true), &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap(), None);
        })
        .await;
        std::fs::remove_dir_all(d.parent().unwrap()).ok();
    }

    /// PK7 (T-DC1b-8): Undo follows the playlist by its id. (a) alice adds a line to Drive (T1), renames it Road (T2), undoes T1: the
    /// line goes from Road, its name stays Road; (c) a new "Drive", then T2's Undo: refused, the name is taken. (d) and (e), the
    /// token's, are the top's (`App::undo_change`). Red first: changes are keyed by name.
    #[tokio::test]
    async fn undo_follows_a_playlist_through_a_rename() {
        let serve = served_with(&["alice"]);
        let (d, s) = service_with(Some(serve.clone())).await;
        as_user("alice", async {
            s.create("Drive", &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap();
            let drive = s.id_of_name("Drive", &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).unwrap();
            let t1 = s.set_entries(&drive, &[], &lines(&["A/1.mp3"]), &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap().unwrap();
            let t2 = s.rename(&drive, "Road", &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap().unwrap();
            let store = s.stores().store_for(Some("alice")).unwrap();
            reverse_kept(&s, &t1, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.expect("(a) T1 acts on Road, the playlist it was made on");
            assert!(store.entries("Road").await.unwrap().is_empty(), "(a) the line goes from Road");
            assert_eq!(s.reach(&drive, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).unwrap().name, "Road", "(a) its name stays Road");
            s.create("Drive", &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap();
            assert_eq!(refused(reverse_kept(&s, &t2, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await), "It changed since; nothing was undone.", "(c) the name Drive is taken");
            assert!(store.has("Road") && store.entries("Drive").await.unwrap().is_empty(), "(c) nothing changes");
        })
        .await;
        std::fs::remove_dir_all(d.parent().unwrap()).ok();
    }

    /// PK7 (b) and (f): a deleted playlist's Undo brings it back as it was, shared again where its owner still may share; dave's Walk,
    /// shared before his Share right was turned off, comes back unshared. Red first: a delete's Undo restores it unshared by design.
    #[tokio::test]
    async fn undo_of_a_delete_brings_back_its_sharing() {
        let serve = served_with(&["alice", "dave"]);
        let (d, s) = service_with(Some(serve.clone())).await;
        let road = as_user("alice", async {
            s.create_with("Road", &lines(&["A/1.mp3", "B/2.mp3"]), &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap();
            let road = s.id_of_name("Road", &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).unwrap();
            s.set_shared(&road, true, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).unwrap();
            let t3 = s.delete(&road, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap().unwrap();
            assert!(!serve.userdata.is_playlist_shared(&PlaylistKey::Id(PlaylistId::from_raw(road.clone()))).unwrap());
            reverse_kept(&s, &t3, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap();
            road
        })
        .await;
        assert_eq!(s.lib.playlists_db().playlist_by_id(&PlaylistId::from_raw(road.clone())).unwrap().map(|p| p.name), Some("Road".to_string()), "(b) by its id");
        assert_eq!(s.stores().store_for(Some("alice")).unwrap().entries("Road").await.unwrap(), ["A/1.mp3", "B/2.mp3"], "(b) its lines");
        assert!(serve.userdata.is_playlist_shared(&PlaylistKey::Id(PlaylistId::from_raw(road.clone()))).unwrap(), "(b) shared with users again: alice still may share");
        let walk = as_user("dave", async {
            s.create_with("Walk", &lines(&["C/3.mp3"]), &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("dave"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap();
            let walk = s.id_of_name("Walk", &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("dave"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).unwrap();
            s.set_shared(&walk, true, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("dave"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).unwrap();
            walk
        })
        .await;
        let mut no_share = serve.accounts.users.get("dave").unwrap().permissions;
        no_share.share = false;
        assert!(serve.accounts.users.set_permissions("dave", no_share).unwrap());
        as_user("dave", async {
            let t = s.delete(&walk, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("dave"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap().unwrap();
            reverse_kept(&s, &t, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("dave"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap();
        })
        .await;
        assert!(s.stores().store_for(Some("dave")).unwrap().has("Walk"), "(f) Walk back with its lines");
        assert!(!serve.userdata.is_playlist_shared(&PlaylistKey::Id(PlaylistId::from_raw(walk.clone()))).unwrap(), "(f) unshared: dave may no longer share");
        std::fs::remove_dir_all(d.parent().unwrap()).ok();
    }

    /// UG2 (T-DC1b-23): a 0.17 token, keyed by the playlist's name, acts on the playlist it was made on or is refused, never on
    /// another that has the name since. Chosen: refused, "That can no longer be undone." (a 0.17 token names no playlist by its id).
    /// Red first: tokens are keyed by name, so it reaches the new "Drive".
    #[tokio::test]
    async fn a_017_token_never_reaches_another_playlist() {
        let serve = served_with(&["alice"]);
        let (d, s) = service_with(Some(serve.clone())).await;
        as_user("alice", async {
            s.create_with("Drive", &lines(&["A/1.mp3"]), &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap();
            let drive = s.id_of_name("Drive", &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).unwrap();
            // Before the step: alice edited Drive, its token kept by the playlist's name.
            let t1 = s.keep(Change::Texts { changes: vec![TextChange { playlist: "Drive".into(), before: String::new(), left: fingerprint("A/1.mp3\n") }] }, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).unwrap();
            s.rename(&drive, "Road", &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap();
            s.create_with("Drive", &lines(&["A/1.mp3"]), &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await.unwrap();
            assert_eq!(refused(reverse_kept(&s, &t1, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("alice"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }).await), "That can no longer be undone.");
            let store = s.stores().store_for(Some("alice")).unwrap();
            assert_eq!(store.entries("Drive").await.unwrap(), ["A/1.mp3"], "the new Drive never changed by a token made on another");
            assert_eq!(store.entries("Road").await.unwrap(), ["A/1.mp3"]);
        })
        .await;
        std::fs::remove_dir_all(d.parent().unwrap()).ok();
    }

    #[tokio::test]
    async fn nothing_is_undone_when_it_changed_since() {
        let (d, s) = service().await;
        let one = vec!["A/1.mp3".to_string()];
        let made = s.create_with("Chill", &one, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().unwrap();
        let cleared = s.edit("Chill", &one, &[], &[], &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().unwrap();
        // Another device (or a sync) changes it meanwhile.
        let store = s.stores().store_for(None).unwrap();
        let nine = vec!["B/9.mp3".to_string()];
        store.set_entries_if("Chill", &[], &nine).await.unwrap();
        assert_eq!(refused(reverse_kept(&s, &cleared, &cratarr_domain::serve::who::Acting::Cratarr).await), "It changed since; nothing was undone.");
        assert_eq!(refused(reverse_kept(&s, &made, &cratarr_domain::serve::who::Acting::Cratarr).await), "It changed since; nothing was undone.");
        assert_eq!(store.entries("Chill").await.unwrap(), nine, "left alone");
        store.set_entries_if("Chill", &nine, &[]).await.unwrap();
        reverse_kept(&s, &cleared, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(store.entries("Chill").await.unwrap(), one, "a refused undo can be tried again");

        let renamed = s.rename("Chill", "Calm", &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().unwrap();
        s.create("Chill", &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(refused(reverse_kept(&s, &renamed, &cratarr_domain::serve::who::Acting::Cratarr).await), "It changed since; nothing was undone.", "the old name is taken");
        store.delete("Chill").await.unwrap();
        reverse_kept(&s, &renamed, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert!(store.has("Chill") && !store.has("Calm"));

        let deleted = s.delete("Chill", &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap().unwrap();
        s.create("Chill", &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        assert_eq!(refused(reverse_kept(&s, &deleted, &cratarr_domain::serve::who::Acting::Cratarr).await), "It changed since; nothing was undone.", "a new one has the name");
        std::fs::remove_dir_all(&d).ok();
    }
}

