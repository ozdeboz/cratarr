//! Room (decision 0084; AL01): what counts against each user's room, read when asked from the catalogue's rows by one rule
//! (SCENARIOS-RUNS-13-14's R.0). An administrator has none (OQ7). It stores nothing: no queue, no state file, no timer (the light
//! rule).
//!
//! What counts against user U, in bytes:
//! - each present file in U's own music (`<own_music>/<U>`, its switch on or off: OQ-R2), unless it is free of room
//!   (`catalogue::FREE_OF_ROOM`: another file holds the same bytes and shares its blocks, in a main library, or in own music as
//!   the one that pays for them; Q5, Q9, (d), OQ-R1);
//! - each present file of a copy in an Incoming library of a record U asked for first, approved, the copy come at or after U
//!   asked (R32, `Requester::of_copy`): only arrived music counts (Q2), whole or partly there.
//!
//! Never a main library's files, anything in a trash (Q4: at once), a parked folder's, nor a fetcher's own download folders (no
//! catalogue folder). Full is `used >= size` (Q3: until under).
//!
//! The disk floor (AL03, 0084) watches the real disk where users' music lands (Q4): below it, users' new Wants wait and Soulseek
//! starts no transfer of theirs; administrators' go on. It is read where the requests' round, a Want, Soulseek's fetch and the health
//! answer run, and keeps only whether the server is short, in the user data's meta (OQ-F3), so a restart reads it as it was.

#[cfg(any(test, feature = "test-utils"))]
use std::collections::HashMap;

#[cfg(any(test, feature = "test-utils"))]
use anyhow::Result;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_store::catalogue::Catalogue;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_catalogue::serve::library::Places;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_served::serve::Serve;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_accounts::serve::users::User;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_domain::settings::LibraryKind;

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    // Shared with the tests of the crates above (test-utils), and with this crate's: the helpers only its own tests
    // call are idle there.
    #![cfg_attr(not(test), allow(dead_code, unused_imports))]
    use super::*;
    use cratarr_requests::app::requests::requesters_in;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use cratarr_domain::ids::AccountId;
    use cratarr_domain::app::requests::APPROVED;
    use cratarr_requests::app::room::Disks;
    use cratarr_requests::app::room::GB;
    use cratarr_requests::app::room::used_by;
    use cratarr_catalogue::catalogue_ext::CatalogueFolders;

    pub fn gb(n: f64) -> u64 {
        (n * GB as f64).round() as u64
    }

    /// The libraries of `room_shape`'s folders, as the library gives them.
    pub fn kinds() -> Vec<(i64, LibraryKind)> {
        let kind = |folder: i64| match folder {
            MUSIC => LibraryKind::Main,
            LIDARR | SOULSEEK => LibraryKind::Incoming,
            _ => LibraryKind::Own,
        };
        (0..FOLDERS.len() as i64).map(|f| (f, kind(f))).collect()
    }

    /// A file's row with no file behind it: on `track`, `size` bytes, its time `mtime`, shared as a copy said, come at `came`.
    #[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
    pub fn put_file(cat: &Catalogue, folder: i64, rel: &str, track: Option<i64>, size: u64, mtime: i64, shared: bool, came: i64) {
        let track = track.map_or("NULL".to_string(), |t| t.to_string());
        cat.execute_for_tests(&format!(
            "INSERT INTO files (folder, rel, size, mtime, state, track, shared, came) VALUES ({folder}, '{rel}', {size}, {mtime}, 1, {track}, {}, {came})",
            i64::from(shared)
        ));
    }

    pub fn room_shape() -> Arc<Serve> {
        room_shape_in(None, None)
    }

    /// AL01's shape (`room_shape`): a server whose catalogue holds Music (folder 0, main), Lidarr's Incoming (1, naming no fetcher,
    /// as production's), Soulseek's (2), and own music: ann's (3), bob's (4), eve's (5), root's (6) and carl's (7). Rows only,
    /// written with their sizes, no file behind them. The data folder `data` where given (its users file, as found there).
    pub fn room_shape_in(data: Option<&Path>, catalogue: Option<&Path>) -> Arc<Serve> {
        let serve = Serve::open_on(data, &|_| None, Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(catalogue, FOLDERS.map(PathBuf::from).to_vec()).unwrap())).unwrap();
        serve.library.set_kinds(kinds());
        serve
    }

    /// A folder's rows as they stand, to see that nothing of an account's is written.
    pub fn rows_of(cat: &Catalogue, folder: i64) -> Vec<String> {
        let db = cat.writer_for_tests();
        let mut st = db
            .prepare("SELECT rel || '|' || ifnull(track, '') || '|' || size || '|' || mtime || '|' || shared || '|' || ifnull(came, '') || '|' || ifnull(trashed, '') FROM files WHERE folder = ?1 ORDER BY rel")
            .unwrap();
        let rows = st.query_map([folder], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        rows
    }

    /// Every account's count added up: one file in two accounts' room, or twice in one's, shows here.
    pub fn total(serve: &Serve) -> u64 {
        used_now(serve).values().sum()
    }

    pub fn used(serve: &Serve, account: &str) -> u64 {
        used_now(serve).get(account).copied().unwrap_or(0)
    }

    /// What counts against each account's room now: the rule's one read, who asked first read now.
    pub fn used_now(serve: &Serve) -> HashMap<String, u64> {
        let (cat, kinds) = (serve.catalogue(), serve.library.kinds());
        used_by(cat, &Places::of(&kinds, &cat.folders()), &requesters_in(cat, &serve.userdata, &kinds)).unwrap()
    }

    pub const MUSIC: i64 = 0;

    pub const LIDARR: i64 = 1;

    pub const SOULSEEK: i64 = 2;

    /// `room_shape`'s catalogue folders, in their order.
    pub const FOLDERS: [&str; 8] = ["/library/music", "/library/lidarr", "/library/soulseek", "/own/ann", "/own/bob", "/own/eve", "/own/root", "/own/carl"];

    pub const ANN: i64 = 3;
    pub const BOB: i64 = 4;

    /// Disks with room to spare, wherever asked: what a test not about the floor hands a Want with (AL03).
    pub struct Roomy;

    impl Disks for Roomy {
        fn free(&self, _: &Path) -> Option<u64> {
            Some(u64::MAX / 2)
        }
    }

    /// The scenarios' disks stand-in (AL03): each folder's disk's free space as a test sets it (none: unreadable), each ask
    /// recorded; asked of a folder not in its map, it panics.
    #[derive(Default)]
    pub struct Stand {
        free: std::sync::Mutex<HashMap<PathBuf, Option<u64>>>,
        size: std::sync::Mutex<HashMap<PathBuf, u64>>,
        asked: std::sync::Mutex<Vec<PathBuf>>,
    }

    impl Stand {
        /// Folders and the free space of their disks, in GB.
        pub fn of(free: &[(&str, f64)]) -> Self {
            let stand = Stand::default();
            for (dir, n) in free {
                stand.set(dir, Some(*n));
            }
            stand
        }

        /// A folder's disk now `n` GB free; none: its free space unreadable.
        pub fn set(&self, dir: &str, n: Option<f64>) {
            self.free.lock().unwrap().insert(PathBuf::from(dir), n.map(gb));
        }

        /// A folder's disk's size, in GB (PL4).
        pub(crate) fn sized(self, dir: &str, n: f64) -> Self {
            self.size.lock().unwrap().insert(PathBuf::from(dir), gb(n));
            self
        }

        /// The folders it was asked of, each once.
        pub(crate) fn asked(&self) -> Vec<PathBuf> {
            let mut asked = self.asked.lock().unwrap().clone();
            asked.sort();
            asked.dedup();
            asked
        }
    }

    impl Disks for Stand {
        fn free(&self, dir: &Path) -> Option<u64> {
            self.asked.lock().unwrap().push(dir.to_path_buf());
            let known = self.free.lock().unwrap().get(dir).copied();
            known.unwrap_or_else(|| panic!("asked of a disk no user's music lands on: {}", dir.display()))
        }

        fn size(&self, dir: &Path) -> Option<u64> {
            self.size.lock().unwrap().get(dir).copied()
        }
    }

    pub fn user(name: &str, admin: bool) -> User {
        User { admin, ..User::named(name) }
    }

    pub const EVE: i64 = 5;

    pub const ROOT: i64 = 6;

    /// `user`'s approved request of `record`, asked at `at`.
    pub fn asking(user: &str, record: i64, at: i64, group: Option<&str>) -> cratarr_store::userdata::parts::requests::Request {
        cratarr_store::userdata::parts::requests::Request {
            id: 0,
            user: AccountId::from_raw(user) /* I2: requests next */,
            album_key: cratarr_domain::ids::AlbumKey::from_raw(format!("k-{user}-{record}")),
            artist_key: "glass harbour".into(),
            release_group: group.map(str::to_string),
            album: format!("Record {record}"),
            artist: "Glass Harbour".into(),
            year: None,
            cover: None,
            at,
            status: APPROVED.into(),
            reason: None,
            decided_by: None,
            decided_at: None,
            fetched: None,
            record: Some(record),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::app_base::own_stores;
    use cratarr_domain::ids::AccountId;
    use super::*;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use super::testing::{FOLDERS, LIDARR, MUSIC, SOULSEEK, gb, kinds, put_file, room_shape, room_shape_in, rows_of, total, used};
    use super::testing::*;
    use super::testing::{EVE, ROOT, asking};
    use cratarr_requests::app::requests_data::UserDataRequests;
    use cratarr_requests::app::room::FLOOR;
    use cratarr_requests::app::room::ROOM;
    use cratarr_requests::app::room::Room;
    use cratarr_requests::app::room::SHORT;
    use cratarr_requests::app::room::SHORT_KEY;
    use cratarr_requests::app::room::default_floor;
    use cratarr_requests::app::room::margin;
    use cratarr_requests::app::room::room_of;
    use cratarr_requests::app::room::rooms;
    use cratarr_requests::app::room::saved_floor;
    use cratarr_requests::app::room::set_floor;
    use cratarr_requests::app::room::short;
    use cratarr_requests::app::room::Floor;
    use cratarr_requests::app::room::space;
    use cratarr_catalogue::catalogue_ext::CatalogueFolders;
    use cratarr_catalogue::catalogue_in_use::CatalogueInUse;

    const CARL: i64 = 7;

    /// PL4 (the owner, 2026-11-21 13:23, "A share of the disk"): with no floor saved, the floor is 10% of the smallest disk it watches,
    /// at most 200 GB, and its margin 10% of the floor, at least 1 GB and at most 10 GB: (a) one 500 GB disk under the Incoming folders
    /// and own music, 50 GB with a 5 GB margin; (b) Incoming on 4 TB and own music on 1 TB, 100 GB with a 10 GB margin; a saved floor
    /// always wins, and one under 100 GB clears 10% above it, not 10 GB. Never above 200 GB by default.
    #[test]
    fn a_new_installs_floor_is_a_tenth_of_its_disk() {
        let (incoming, own) = (PathBuf::from("/srv/incoming"), PathBuf::from("/srv/own"));
        let dirs = [incoming.clone(), own.clone()];
        let one = Stand::of(&[("/srv/incoming", 400.0), ("/srv/own", 400.0)]).sized("/srv/incoming", 500.0).sized("/srv/own", 500.0);
        assert_eq!((default_floor(&one, &dirs), margin(default_floor(&one, &dirs))), (gb(50.0), gb(5.0)), "(a) a tenth of 500 GB");
        let two = Stand::of(&[("/srv/incoming", 3000.0), ("/srv/own", 900.0)]).sized("/srv/incoming", 4000.0).sized("/srv/own", 1000.0);
        assert_eq!((default_floor(&two, &dirs), margin(default_floor(&two, &dirs))), (gb(100.0), gb(10.0)), "(b) a tenth of the smaller disk");
        let big = Stand::of(&[("/srv/incoming", 9000.0)]).sized("/srv/incoming", 16_000.0);
        assert_eq!(default_floor(&big, &[incoming.clone()]), FLOOR, "never above 200 GB by default");
        assert_eq!(margin(gb(30.0)), gb(3.0), "a saved 30 GB floor clears 10% above it");
        assert_eq!(margin(gb(5.0)), gb(1.0), "at least 1 GB");
        // The floor the disks are read against: the default, short below it, and an administrator's floor wins.
        let serve = room_shape();
        let small = Stand::of(&[("/srv/incoming", 40.0), ("/srv/own", 300.0)]).sized("/srv/incoming", 500.0).sized("/srv/own", 500.0);
        let read = space(&serve.userdata, &small, &dirs);
        assert_eq!((read.floor, read.short, read.default), (gb(50.0), true, true), "40 GB free under a 50 GB floor: short");
        set_floor(&serve.userdata, gb(30.0)).unwrap();
        let read = space(&serve.userdata, &small, &dirs);
        assert_eq!((read.floor, read.short, read.default), (gb(30.0), false, false), "a saved floor wins");
        let _ = own;
    }

    /// AL01.2 (Q2): ann's room is 100 GB, 99 used by her own music, with 30 open Wants and nothing of them arrived: still 99, not
    /// full. One 3 GB album arrives in Lidarr's Incoming: 102; 3 of another's 10 files in Soulseek's: 102.9. Never a Want counted
    /// before its music arrives; slskd's and Lidarr's own download folders are no catalogue folder.
    #[test]
    fn only_arrived_music_counts() {
        let serve = room_shape();
        let cat = serve.catalogue();
        put_file(cat, ANN, "A/1.flac", Some(1), gb(99.0), 10, false, 100);
        let wants: Vec<i64> = (0..30).map(|n| cat.record_for_tests(&format!("Want {n}"), 10)).collect();
        for record in &wants {
            serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &asking("ann", *record, 1000, Some("00000000-0000-4000-8000-000000000301")))).unwrap();
        }
        let ann = user("ann", false);
        assert_eq!(room_of(&ann, used(&serve, "ann")), Some(Room { size: gb(100.0), used: gb(99.0), full: false }), "nothing arrived");
        cat.copy_for_tests(wants[0], cratarr_domain::ids::FolderKey::of_row(LIDARR));
        cat.execute_for_tests(&format!("UPDATE files SET size = {}, came = 2000 WHERE folder = {LIDARR}", gb(0.3)));
        assert_eq!(used(&serve, "ann"), gb(102.0), "one album arrived");
        cat.copy_for_tests(wants[1], cratarr_domain::ids::FolderKey::of_row(SOULSEEK));
        cat.execute_for_tests(&format!(
            "DELETE FROM files WHERE folder = {SOULSEEK} AND rel NOT IN (SELECT rel FROM files WHERE folder = {SOULSEEK} ORDER BY rel LIMIT 3)"
        ));
        cat.execute_for_tests(&format!("UPDATE files SET size = {}, came = 2000 WHERE folder = {SOULSEEK}", gb(0.3)));
        assert_eq!(used(&serve, "ann"), gb(102.9), "three of its ten files: partly there counts");
        assert_eq!(room_of(&ann, used(&serve, "ann")).map(|r| r.full), Some(true));
    }

    /// AL01.8 (OQ7, OQ-R3): root (300 GB of own music) and carl (150 GB) are administrators, bob a user. Root and carl have no room,
    /// never full; the users' list has bob's alone. Carl made a user: 100 GB, 150 used, over; an administrator again: none; a room
    /// of 200 GB set on him meanwhile is kept, and his once he is a user again. Never an administrator's room read "full". Its Wants
    /// (AL02): root's is handed (the strict Lidarr expects his alone); carl's, a user over his room, waits, Lidarr not asked. Never an
    /// administrator's Want waiting for room.
    #[tokio::test]
    async fn an_administrator_has_no_room_and_a_user_made_of_one_has() {
        use crate::app::app_catalogue::testing::{Copies, Strict, acting, not_had};
        use cratarr_requests::app::requests::{Hands, WAITS_FOR_ROOM, ask_record_with};
        const S: &str = "00000000-0000-4000-8000-000000000411";
        const C: &str = "00000000-0000-4000-8000-000000000412";
        let serve = room_shape();
        let cat = serve.catalogue();
        for (name, admin) in [("root", true), ("carl", true), ("bob", false)] {
            serve.accounts.users.create(name, "pw", admin).unwrap();
        }
        put_file(cat, ROOT, "R/1.flac", Some(11), gb(300.0), 10, false, 100);
        put_file(cat, CARL, "C/1.flac", Some(12), gb(150.0), 10, false, 100);
        let room = |name: &str| rooms(&serve.library, &serve.catalogue, &cratarr_requests::app::requests::ServedRequesters::new(serve.library.clone(), serve.catalogue.clone(), serve.userdata.clone()), &[serve.accounts.users.get(name).unwrap()]).unwrap().get(name).copied();
        assert_eq!((room("root"), room("carl")), (None, None), "administrators: no room");
        let listed = rooms(&serve.library, &serve.catalogue, &cratarr_requests::app::requests::ServedRequesters::new(serve.library.clone(), serve.catalogue.clone(), serve.userdata.clone()), &serve.accounts.users.all()).unwrap();
        assert_eq!(listed.keys().collect::<Vec<_>>(), ["bob"], "each user's room, none for the administrators");
        let (strict, house) = (Strict::expecting_wants(&[S]), Copies::none());
        let h = Hands { lidarr: Some(&strict), soulseek: false, house: &house, floor: Floor { data_dir: None, disks: &Roomy } };
        let (s, c) = (not_had(&serve, "Signal", S), not_had(&serve, "Carl's Want", C));
        let roots = acting("root", true, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("root"), s, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("root"), admin: true, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        assert_ne!(roots.fetched.as_deref(), Some(WAITS_FOR_ROOM), "an administrator's Want never waits: {roots:?}");
        assert_eq!(strict.wanted(), [S], "root's handed: no room, whatever he holds");
        serve.accounts.users.set_admin("carl", false, Some("root")).unwrap();
        assert_eq!(room("carl"), Some(Room { size: gb(100.0), used: gb(150.0), full: true }), "a user now: 100 GB, 150 used, over");
        let carls = acting("carl", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("carl"), c, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("carl"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        assert_eq!(serve.userdata.request(carls.id).unwrap().unwrap().fetched.as_deref(), Some(WAITS_FOR_ROOM), "a user over room: his new Want waits");
        assert_eq!(strict.wanted(), [S], "Lidarr not asked for carl's");
        assert!(strict.violations().is_empty(), "{:?}", strict.violations());
        serve.accounts.users.set_admin("carl", true, Some("root")).unwrap();
        assert_eq!(room("carl"), None, "an administrator again: none");
        serve.accounts.users.set_room("carl", gb(200.0)).unwrap();
        assert_eq!(room("carl"), None, "a room set on an administrator: none while he is one");
        serve.accounts.users.set_admin("carl", false, Some("root")).unwrap();
        assert_eq!(room("carl"), Some(Room { size: gb(200.0), used: gb(150.0), full: false }), "the 200 set, his as a user (OQ-R3)");
        assert_eq!(room("root"), None);
    }

    /// The libraries as the library lists them (`Active::libraries`) with own music switched off for `off` (0.17: the folder stays
    /// in use, no one's), each by its catalogue folder; and the own ones' owners.
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn listed(cat: &Catalogue, off: &[&str]) -> (Vec<(i64, LibraryKind)>, Vec<(String, Option<String>)>) {
        use cratarr_store::{settings::Libraries, settings::LibrarySetting, settings::SourceConfig};
        let placed = |id: &str| cratarr_store::placement::PlacedLibrary { id: id.into(), name: id.into(), folders: vec![id.into()], paths: Vec::new(), read_only: false };
        let values = [(cratarr_store::settings::OWN_MUSIC.to_string(), serde_json::json!("/own")), (cratarr_store::settings::OWN_MUSIC_OFF.to_string(), serde_json::json!(off))].into_iter().collect();
        let libraries = Libraries(vec![
            LibrarySetting::new(FOLDERS[0], LibraryKind::Main),
            LibrarySetting::new(FOLDERS[1], LibraryKind::Incoming),
            LibrarySetting::new(FOLDERS[2], LibraryKind::Incoming),
        ]);
        let cfg = SourceConfig { id: "cratarr".into(), kind: cratarr_core::source::cratarr::KIND.id.into(), enabled: true, libraries, values };
        let placement = cratarr_store::placement::Placement { roots: Vec::new(), libraries: FOLDERS.iter().map(|f| placed(f)).collect() };
        let a = cratarr_base::app::library::Active { cfg, source: None, placement, error: None };
        let used = a.libraries();
        let folders = cat.folders();
        let kinds = used.iter().filter_map(|u| Some((folders.id_of(Path::new(&u.id))?.number(), u.kind))).collect();
        (kinds, used.into_iter().filter(|u| u.kind == LibraryKind::Own).map(|u| (u.id, u.owner)).collect())
    }

    /// AL01.9 (INTERACTIONS top 7, I27; OQ-R2): ann's own music parked (its rows kept) counts nothing; eve's switched off holds
    /// 5 GB in her folder, a library in use with no owner, and counts 5 GB both while off and once on again. Never a parked file
    /// counted; never switching own music off a way to empty a room.
    #[test]
    fn parked_files_count_nothing_and_the_switch_changes_nothing() {
        let serve = room_shape();
        let cat = serve.catalogue();
        put_file(cat, ANN, "A/1.flac", Some(1), gb(2.0), 10, false, 100);
        put_file(cat, EVE, "E/1.flac", Some(2), gb(5.0), 10, false, 100);
        let (kinds, owners) = listed(cat, &["eve"]);
        assert!(owners.contains(&("/own/eve".to_string(), None)), "switched off: her folder in use, no one's: {owners:?}");
        serve.library.set_kinds(kinds);
        assert_eq!(used(&serve, "eve"), gb(5.0), "switched off: as before");
        let (kinds, owners) = listed(cat, &[]);
        assert!(owners.contains(&("/own/eve".to_string(), Some("eve".to_string()))));
        serve.library.set_kinds(kinds);
        assert_eq!(used(&serve, "eve"), gb(5.0), "on again: the same");
        assert_eq!(used(&serve, "ann"), gb(2.0));
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, FOLDERS.iter().filter(|f| **f != "/own/ann").map(PathBuf::from).collect())).unwrap();
        let (kinds, _) = listed(cat, &[]);
        serve.library.set_kinds(kinds);
        assert_eq!(used(&serve, "ann"), 0, "parked: nothing");
        assert_eq!(total(&serve), gb(5.0), "a parked file counted for no one");
    }

    /// AL01.10 (Q3): a users file as 0.16 left production's (users asking with no yes of their own, accounts from the directory, an
    /// administrator with `"permissions": {}`), no room anywhere; bob's own music holds 130 GB. 0.17 starts: bob's room is 100 GB,
    /// 130 used, over; nothing removed or moved, the users file as it was. Never a file of bob's touched, nor a room over 100 GB
    /// given at the upgrade. Bob then Wants a record not had (AL02): it waits, Lidarr not asked, his rows and the file as they were.
    #[tokio::test]
    async fn over_room_at_the_upgrade_removes_nothing() {
        let data = std::env::temp_dir().join(format!("cratarr-room-upgrade-{}", std::process::id()));
        std::fs::remove_dir_all(&data).ok();
        std::fs::create_dir_all(&data).unwrap();
        let asks = r#"{ "offline": true, "playlists": true, "share": true, "links": false, "request": true, "auto_approve": false, "manage_requests": false }"#;
        let file = format!(
            r#"[
  {{ "name": "root", "password": "", "admin": true, "directory": true, "permissions": {{}} }},
  {{ "name": "carl", "password": "carl's", "admin": true, "permissions": {asks} }},
  {{ "name": "ann", "password": "", "directory": true, "permissions": {asks} }},
  {{ "name": "bob", "password": "", "directory": true, "permissions": {asks} }},
  {{ "name": "cy", "password": "", "directory": true, "permissions": {{ "offline": false, "playlists": false, "share": false, "links": false, "request": true, "auto_approve": false, "manage_requests": false }} }},
  {{ "name": "dee", "password": "dee's", "permissions": {asks} }},
  {{ "name": "eve", "password": "eve's", "permissions": {asks} }}
]"#
        );
        let users_file = data.join("subsonic-users.json");
        std::fs::write(&users_file, &file).unwrap();
        let serve = room_shape_in(Some(&data), None);
        let cat = serve.catalogue();
        for n in 0..13 {
            put_file(cat, BOB, &format!("B/{n}.flac"), Some(100 + n), gb(10.0), 10, false, 100);
        }
        let his = rows_of(cat, BOB);
        let all = serve.accounts.users.all();
        assert!(all.iter().all(|u| u.room_bytes.is_none()), "no room in the file: none set");
        let rooms = rooms(&serve.library, &serve.catalogue, &cratarr_requests::app::requests::ServedRequesters::new(serve.library.clone(), serve.catalogue.clone(), serve.userdata.clone()), &all).unwrap();
        assert_eq!(rooms.get("bob"), Some(&Room { size: gb(100.0), used: gb(130.0), full: true }), "the default room, 130 used, over");
        assert_eq!(rooms.len(), 5, "each user's room; none for the two administrators");
        assert!(rooms.values().all(|r| r.size == ROOM), "no room over 100 GB given");
        // Bob's Want after the upgrade, over room (AL01.10's Want part): it waits, Lidarr asked nothing.
        use crate::app::app_catalogue::testing::{Copies, Strict, acting, not_had};
        use cratarr_requests::app::requests::{Hands, WAITS_FOR_ROOM, ask_record_with};
        let (strict, house) = (Strict::expecting_nothing(), Copies::none());
        let h = Hands { lidarr: Some(&strict), soulseek: false, house: &house, floor: Floor { data_dir: serve.data_dir.as_deref(), disks: &Roomy } };
        let wanted = not_had(&serve, "After the Upgrade", "00000000-0000-4000-8000-000000000421");
        let asked = acting("bob", false, ask_record_with(&h, &own_stores(&serve), &AccountId::from_raw("bob"), wanted, &cratarr_domain::serve::who::Acting::Account { account: cratarr_domain::ids::AccountId::from_raw("bob"), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true })).await.unwrap();
        assert_eq!(serve.userdata.request(asked.id).unwrap().unwrap().fetched.as_deref(), Some(WAITS_FOR_ROOM), "his Want waits");
        assert!(strict.wanted().is_empty() && strict.violations().is_empty(), "Lidarr asked nothing: {:?}", strict.violations());
        assert_eq!(rows_of(cat, BOB), his, "nothing of bob's removed or moved");
        assert_eq!(std::fs::read_to_string(&users_file).unwrap(), file, "the users file as it was");
        std::fs::remove_dir_all(&data).ok();
    }

    /// Rows at production's size (AL01.11; DATA-CENSUS-0.17): 34,461 files of 30 MB over Music (24,747), Lidarr's Incoming
    /// (9,328) and Soulseek's (386); bob's own music of 1,000 originals, ann's of 1,000 copies (500 of Music's files, 500 of
    /// bob's), sharing their blocks; 91 records of ten files each in Lidarr's Incoming, come after they were asked for, each asked
    /// for by one of the five users in turn, 79 of them with a group.
    fn production_rows(serve: &Serve) {
        let cat = serve.catalogue();
        let n = |to: i64| format!("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {to})");
        cat.execute_for_tests(&format!("{} INSERT INTO tracks (id, born) SELECT i, 1 FROM n;", n(35_461)));
        cat.execute_for_tests(&format!(
            "{} INSERT INTO files (folder, rel, size, mtime, state, track, came) SELECT CASE WHEN i <= 24747 THEN 0 WHEN i <= 34075 THEN 1 ELSE 2 END,
               'A' || (i / 10) || '/' || i || '.flac', 30000000, 1, 1, i, 1000 FROM n;",
            n(34_461)
        ));
        cat.execute_for_tests(&format!(
            "{} INSERT INTO files (folder, rel, size, mtime, state, track, came, shared) SELECT {BOB}, 'B/' || i || '.flac', 30000000, 1, 1, i + 34461, 500, 0 FROM n;",
            n(1_000)
        ));
        cat.execute_for_tests(&format!(
            "INSERT INTO files (folder, rel, size, mtime, state, track, came, shared)
               SELECT {ANN}, 'C/' || rel, size, mtime, 1, track, 2000, 1 FROM files WHERE (folder = {MUSIC} AND track <= 500) OR (folder = {BOB} AND track <= 34961);"
        ));
        cat.execute_for_tests(&format!("{} INSERT INTO records (id, born, title, artist) SELECT i, 1, 'Record ' || i, 'Glass Harbour' FROM n;", n(91)));
        cat.execute_for_tests("UPDATE tracks SET record = (id - 24748) / 10 + 1 WHERE id BETWEEN 24748 AND 25657;");
        let users = ["ann", "bob", "cy", "dee", "eve"];
        for record in 1..=91i64 {
            let group = (record <= 79).then(|| format!("00000000-0000-4000-8000-{record:012}"));
            serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_request(ud_tx, &asking(users[(record as usize - 1) % 5], record, 500, group.as_deref()))).unwrap();
        }
    }

    /// AL01.11: the rooms of all seven accounts, as the Users panel asks them, at production's size: one statement on a reader of
    /// its own, answered while a build holds the writer, its time printed; nothing of `analysis_shape` read; never a query per file
    /// or per request (K3: the statements run and the tables read, as the catalogue's fence saw them). Who asked first for what is the requesters' kept read (R16), the Albums
    /// page's, read once here before. The counts: ann's own copies all free, her 19 arrivals; bob's 1,000 originals and his 18.
    #[test]
    fn every_accounts_room_is_one_read() {
        let dir = std::env::temp_dir().join(format!("cratarr-room-one-read-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let serve = room_shape_in(None, Some(&dir.join("catalogue.sqlite")));
        production_rows(&serve);
        for (name, admin) in [("root", true), ("carl", true), ("ann", false), ("bob", false), ("cy", false), ("dee", false), ("eve", false)] {
            serve.accounts.users.create(name, "pw", admin).unwrap();
        }
        let cat = serve.catalogue();
        let asked = Arc::new(cratarr_requests::app::requests::ServedRequesters::new(serve.library.clone(), serve.catalogue.clone(), serve.userdata.clone()));
        assert_eq!(asked.read().len(), 91, "who asked for what, as the Albums page reads it");
        let fence = cat.fence_for_tests(cratarr_core::db::fence::Fence { read_not: &["analysis_shape"], write_only: Some(&[]) });
        let opened = cat.readers_for_tests();
        let build = cat.writer_for_tests();
        let (tx, rx) = std::sync::mpsc::channel();
        let s = serve.clone();
        std::thread::spawn(move || {
            let at = std::time::Instant::now();
            let rooms = rooms(&s.library, &s.catalogue, &asked, &s.accounts.users.all());
            tx.send((rooms.map_err(|e| e.to_string()), at.elapsed())).ok()
        });
        let (rooms, took) = rx.recv_timeout(std::time::Duration::from_secs(60)).expect("answered while a build holds the writer");
        drop(build);
        let rooms = rooms.unwrap();
        let seen = fence.seen();
        drop(fence);
        eprintln!("every account's room, 36,461 files and 91 requests: {took:?}");
        assert_eq!(seen.runs, 1, "one statement for them all: {seen:?}");
        assert!(seen.refused.is_empty() && seen.written.is_empty(), "nothing of the shape read, nothing written: {seen:?}");
        assert_eq!(cat.readers_for_tests() - opened, 1, "one reader for them all");
        assert_eq!(rooms.len(), 5, "the five users'; none for the administrators");
        let used = |name: &str| rooms[name].used;
        assert_eq!(used("ann"), 19 * 10 * 30_000_000, "her copies all free, her 19 arrivals");
        assert_eq!(used("bob"), 1_000 * 30_000_000 + 18 * 10 * 30_000_000, "his originals and his 18");
        assert_eq!((used("cy"), used("dee"), used("eve")), (18 * 300_000_000, 18 * 300_000_000, 18 * 300_000_000));
        std::fs::remove_dir_all(&dir).ok();
    }

    // AL03 (run 13): the disk floor (SCENARIOS-RUNS-13-14's AL03.4-AL03.6; the owner's Q4 and Q6; OQ-F2, OQ-F3).

    /// The lines `f` says in the log of the floor's own (`room`).
    fn floor_said(f: impl FnOnce()) -> Vec<String> {
        cratarr_core::diagnostics::testing::logged_lines(f).into_iter().filter(|l| l.starts_with("room: ")).collect()
    }

    /// AL03.4 (OQ-F3): the floor 200 GB (none set: 0084's), the disk at 199.9, 200.1, 199.95, 205, a restart, 205 and 210.5 GB in
    /// turn, the flag read after each: on at 199.9, still on at 200.1, 199.95 and 205, after the restart too, off at 210.5 (the floor
    /// and 10 GB). So it changes twice, each said once in the log, and the user data's meta keeps it over the restart. Never flapping
    /// at the floor; never a restart turning it off.
    #[test]
    fn the_flag_flips_once_per_crossing() {
        let data = std::env::temp_dir().join(format!("cratarr-room-floor-{}", std::process::id()));
        std::fs::remove_dir_all(&data).ok();
        std::fs::create_dir_all(&data).unwrap();
        let dirs = [PathBuf::from(FOLDERS[1])];
        let stand = Stand::of(&[(FOLDERS[1], 199.9)]);
        let read = |serve: &Serve, n: f64, seen: &mut Vec<bool>| {
            stand.set(FOLDERS[1], Some(n));
            seen.push(short(&serve.userdata, &stand, &dirs));
        };
        let mut seen = Vec::new();
        let serve = room_shape_in(Some(&data), None);
        assert_eq!((saved_floor(&serve.userdata), default_floor(&stand, &dirs)), (None, gb(200.0)), "none set: 200 GB where no disk's size is read");
        let mut said = floor_said(|| {
            for n in [199.9, 200.1, 199.95, 205.0] {
                read(&serve, n, &mut seen);
            }
        });
        drop(serve);
        let serve = room_shape_in(Some(&data), None);
        assert_eq!(serve.userdata.meta(SHORT_KEY).unwrap().as_deref(), Some(SHORT), "kept in the user data's meta over the restart");
        said.extend(floor_said(|| {
            for n in [205.0, 210.5] {
                read(&serve, n, &mut seen);
            }
        }));
        assert_eq!(seen, [true, true, true, true, true, false], "on below the floor, off only at the floor and 10 GB, a restart changing nothing");
        assert_eq!(said.len(), 2, "twice, once per crossing: {said:?}");
        assert!(said[0].contains("short of space") && said[1].contains("space again"), "{said:?}");
        drop(serve);
        std::fs::remove_dir_all(&data).ok();
    }

    /// AL03.6 (OQ-F2): Music alone on a disk with 50 GB free; Lidarr's and Soulseek's Incoming, an Uploads library and the own-music
    /// folder on one with 900 GB: Music's disk alone pauses no one. That disk at 150 GB: short. Its free space then unreadable: not
    /// short, said once in the log however often it is read. The stand-in is asked only of the Incoming libraries' folders (Uploads
    /// among them) and the own-music folder: never of Music's, of each account's own folder, nor of the data folder (it panics).
    #[test]
    fn the_floor_reads_the_disks_users_music_lands_on() {
        use cratarr_store::{settings::Libraries, settings::Saved, settings::SourceConfig};
        const UPLOADS: &str = "/library/uploads";
        let data = std::env::temp_dir().join(format!("cratarr-room-disks-{}", std::process::id()));
        std::fs::remove_dir_all(&data).ok();
        std::fs::create_dir_all(&data).unwrap();
        let values = [(cratarr_store::settings::OWN_MUSIC.to_string(), serde_json::json!("/own"))].into_iter().collect();
        let cfg = SourceConfig { id: "cratarr".into(), kind: cratarr_core::source::cratarr::KIND.id.into(), enabled: true, libraries: Libraries::default(), values };
        cratarr_store::settings::save(&data.join("settings.json"), &Saved { sources: vec![cfg], ..Saved::default() }).unwrap();
        let folders: Vec<PathBuf> = FOLDERS.iter().chain([&UPLOADS]).map(|f| PathBuf::from(*f)).collect();
        let serve = Serve::open_on(Some(&data), &|_| None, Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, folders).unwrap())).unwrap();
        serve.library.set_kinds(kinds().into_iter().chain([(FOLDERS.len() as i64, LibraryKind::Incoming)]).collect());
        assert_eq!(serve.data_dir.as_deref().and_then(cratarr_store::settings::own_music), Some(PathBuf::from("/own")));
        let lands = [FOLDERS[1], FOLDERS[2], UPLOADS, "/own"];
        let stand = Stand::of(&[(FOLDERS[0], 50.0)]);
        for d in lands {
            stand.set(d, Some(900.0));
        }
        let floor = Floor { data_dir: serve.data_dir.as_deref(), disks: &stand };
        assert!(!floor.short(&serve.library, &serve.catalogue, &serve.userdata), "Music's disk alone pauses no one");
        let mut where_music_lands: Vec<PathBuf> = lands.iter().map(|d| PathBuf::from(*d)).collect();
        where_music_lands.sort();
        assert_eq!(stand.asked(), where_music_lands, "only the Incoming libraries' folders and the own-music folder");
        for d in lands {
            stand.set(d, Some(150.0));
        }
        assert!(floor.short(&serve.library, &serve.catalogue, &serve.userdata), "the disk users' music lands on at 150 GB");
        for d in lands {
            stand.set(d, None);
        }
        let said = floor_said(|| {
            assert!(!floor.short(&serve.library, &serve.catalogue, &serve.userdata), "unreadable: not short");
            assert!(!floor.short(&serve.library, &serve.catalogue, &serve.userdata), "read again: still not");
        });
        assert_eq!(said.len(), 1, "said once in the log: {said:?}");
        assert!(said[0].contains("could not be read"), "{said:?}");
        assert_eq!(stand.asked(), where_music_lands, "never Music's, an account's own folder, nor the data folder");
        drop(serve);
        std::fs::remove_dir_all(&data).ok();
    }
}
