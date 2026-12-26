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

use cratarr_domain::ids::FolderKey;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::Serialize;

use cratarr_domain::request::Requester;
use cratarr_store::catalogue::Catalogue;
use cratarr_catalogue::serve::library::Places;
use cratarr_accounts::serve::users::User;
use cratarr_domain::settings::LibraryKind;
use cratarr_store::userdata::UserData;
use crate::app::requests_data::UserDataRequests;
use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueMoves};
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;

/// A GB as room counts it (OQ-R5): 10^9 bytes.
pub const GB: u64 = 1_000_000_000;
/// A user's room where an administrator set none (0084).
pub const ROOM: u64 = 100 * GB;

/// The GB a room's or the floor's body gives (`{"gb": …}`, AL04.4): a number from 0, with decimals; none for anything else (text, `null`,
/// none at all, a negative), which the routes refuse with 400 in their own words, never the 422 a typed body would get. Pure.
pub fn gb_given(body: &serde_json::Value) -> Option<f64> {
    body.get("gb").and_then(serde_json::Value::as_f64).filter(|gb| gb.is_finite() && *gb >= 0.0)
}

/// A user's room: its size and what counts against it, in bytes, and whether it is full.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
pub struct Room {
    pub size: u64,
    pub used: u64,
    pub full: bool,
}

/// `user`'s room with `used` counted against it: none for an administrator (OQ7; a room set on one is kept for when it is a user
/// again, OQ-R3). Pure.
pub fn room_of(user: &User, used: u64) -> Option<Room> {
    (!user.admin).then(|| {
        let size = user.room_bytes.unwrap_or(ROOM);
        Room { size, used, full: used >= size }
    })
}

/// What counts against each account's room (R.0), all at once: one read of the catalogue (`Catalogue::room_rows`), with who asked
/// first for what (`asked`, as `requests::requesters` has it). An account with nothing counted is not there. Blocking.
pub fn used_by(cat: &Catalogue, places: &Places, asked: &HashMap<i64, Requester>) -> Result<HashMap<String, u64>> {
    let own: Vec<i64> = places.own.iter().map(|(folder, _)| *folder).collect();
    let records: Vec<i64> = asked.keys().copied().collect();
    let rows = cat.room_rows(&own, &places.main, &places.incoming, &records)?;
    let mut used: HashMap<String, u64> = HashMap::new();
    for (folder, bytes) in rows.own {
        if let Some((_, account)) = places.own.iter().find(|(f, _)| *f == folder) {
            *used.entry(account.clone()).or_default() += bytes;
        }
    }
    for copy in rows.copies {
        if let Some(r) = asked.get(&copy.record).filter(|r| r.of_copy(copy.came)) {
            *used.entry(r.user.clone()).or_default() += copy.bytes;
        }
    }
    Ok(used)
}

/// The rooms of `users` on this server, every one from one read (`used_by`, AL01.11), each by its name: none for an
/// administrator. Who asked first for what is the requesters' kept read (R16, the Albums page's). Blocking.
pub fn rooms(library: &cratarr_index::serve::library::Library, catalogue: &std::sync::Arc<Catalogue>, asked: &super::requests::ServedRequesters, users: &[User]) -> Result<HashMap<String, Room>> {
    if users.iter().all(|u| u.admin) {
        return Ok(HashMap::new());
    }
    rooms_in(catalogue, &library.kinds(), &asked.read(), users)
}

/// [`rooms`] from the catalogue `cat`, each catalogue folder's library as `kinds` has it, and who asked first for what (`asked`):
/// one read (`used_by`). What a Want reads to wait or go (AL02), who asked read then. Blocking.
pub fn rooms_in(cat: &Catalogue, kinds: &[(i64, LibraryKind)], asked: &HashMap<i64, Requester>, users: &[User]) -> Result<HashMap<String, Room>> {
    let used = used_by(cat, &Places::of(kinds, &cat.folders()), asked)?;
    Ok(users.iter().filter_map(|u| Some((u.name.clone(), room_of(u, used.get(&u.name).copied().unwrap_or(0))?))).collect())
}

// ---- The disk floor (AL03)

/// The most a floor is by default (0084's 200 GB, the owner's NAS), and what an install upgrading from 0.17 keeps as saved (PL4 (c)).
pub const FLOOR: u64 = 200 * GB;
/// The most the margin is: how far above the floor the disks must be before the server is no longer short (OQ-F3), so it changes
/// once per crossing, never flapping at the floor. 10% of the floor, at least 1 GB (`margin`).
pub const MARGIN: u64 = 10 * GB;
/// The floor an administrator set, in bytes, as the user data's meta keeps it.
const FLOOR_KEY: &str = "room:floor";
/// Whether the server is short of space, as last read (OQ-F3), in the user data's meta: `SHORT`, `CLEAR`, or `UNREADABLE` (the
/// disks' free space could not be read, said once in the log).
pub const SHORT_KEY: &str = cratarr_store::userdata::SHORT_OF_SPACE;
pub const SHORT: &str = cratarr_store::userdata::SHORT;
const CLEAR: &str = "clear";
const UNREADABLE: &str = "unreadable";

/// The free space of the disk a folder is on (OQ-F2): the system's own on the server (`folders::free`); the tests' stand in. And the
/// disk's size (`folders::size`), which a floor where none is saved is a share of (PL4); none where it can't be read.
pub trait Disks: Send + Sync {
    fn free(&self, dir: &Path) -> Option<u64>;
    fn size(&self, _dir: &Path) -> Option<u64> {
        None
    }
}

/// The disks themselves.
pub struct TheDisks;

impl Disks for TheDisks {
    fn free(&self, dir: &Path) -> Option<u64> {
        cratarr_base::folders::free(dir)
    }

    fn size(&self, dir: &Path) -> Option<u64> {
        cratarr_base::folders::size(dir)
    }
}

/// The disk floor (AL03) as whoever asks holds it: where users' music lands beside the libraries' own folders, and the disks.
#[derive(Clone, Copy)]
pub struct Floor<'a> {
    /// The data folder, whose settings name the own-music folder (none: all in memory, and none named).
    pub data_dir: Option<&'a Path>,
    pub disks: &'a dyn Disks,
}

impl Floor<'_> {
    /// The folders the floor reads (OQ-F2): those users' music lands on, each Incoming library's (Lidarr's, Soulseek's, an
    /// Uploads library's) and the own-music folder; never a main library's, nor the data folder. Blocking.
    pub fn folders(&self, library: &cratarr_index::serve::library::Library, catalogue: &Catalogue) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = Vec::new();
        let folders = catalogue.folders();
        let places = Places::of(&library.kinds(), &folders);
        dirs.extend(places.incoming.iter().filter_map(|f| folders.get(FolderKey::of_row(*f)).cloned()));
        dirs.extend(self.data_dir.and_then(cratarr_store::settings::own_music));
        dirs.sort();
        dirs.dedup();
        dirs
    }

    /// [`space`] on its folders now. Blocking.
    pub fn space(&self, library: &cratarr_index::serve::library::Library, catalogue: &Catalogue, userdata: &UserData) -> Space {
        space(userdata, self.disks, &self.folders(library, catalogue))
    }

    /// Whether the server is short of space now ([`short`], on its folders). Blocking.
    pub fn short(&self, library: &cratarr_index::serve::library::Library, catalogue: &Catalogue, userdata: &UserData) -> bool {
        short(userdata, self.disks, &self.folders(library, catalogue))
    }
}

/// The floor and the disks as just read (AL03): the floor, the lowest free space of the disks users' music lands on (none where none
/// could be read), and whether the server is short of space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Space {
    pub floor: u64,
    pub free: Option<u64>,
    pub short: bool,
    /// No floor saved: the floor is the default (PL4: "10% of the smallest disk it watches").
    pub default: bool,
}

/// The floor an administrator saved, in bytes, where one is. Blocking.
pub fn saved_floor(ud: &UserData) -> Option<u64> {
    ud.meta(FLOOR_KEY).ok().flatten().and_then(|v| v.parse().ok())
}

/// The floor where none is saved (PL4, the owner 2026-11-21, "A share of the disk"): 10% of the smallest disk the floor reads
/// (`dirs`), at most `FLOOR`; `FLOOR` where no disk's size can be read. Blocking.
pub fn default_floor(disks: &dyn Disks, dirs: &[PathBuf]) -> u64 {
    dirs.iter().filter_map(|d| disks.size(d)).min().map_or(FLOOR, |smallest| (smallest / 10).min(FLOOR))
}

/// How far above `floor` the disks must be before the server is no longer short (OQ-F3, PL4): 10% of the floor, at least 1 GB and at
/// most `MARGIN`, so a small disk isn't held three times its floor. Pure.
pub fn margin(floor: u64) -> u64 {
    (floor / 10).clamp(GB, MARGIN)
}

/// What a floor where none is saved is, in the Settings' words (PL4).
pub const DEFAULT_WHY: &str = "10% of the smallest disk it watches";

/// The floor an administrator sets, in bytes. Blocking.
pub fn set_floor(ud: &UserData, bytes: u64) -> Result<()> {
    ud.file().write_blocking(|ud_tx| ud.set_meta(ud_tx, FLOOR_KEY, &bytes.to_string()))
}

/// The disks read against the floor now (AL03): the lowest free space of `dirs`' disks (OQ-F2); short below the floor, no longer
/// short only from the floor plus `MARGIN`, and between the two as it was (OQ-F3). Free space none of them could be read for is not
/// short, said once in the log. Whether it is short is kept in the user data's meta when it changes, and said in the log; once it is
/// no longer short, Soulseek's downloads are woken, which lets the fetches it held go (`soulseek::space_back`). One read at a time.
/// Blocking.
pub fn space(ud: &UserData, disks: &dyn Disks, dirs: &[PathBuf]) -> Space {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|p| p.into_inner());
    let (floor, default) = match saved_floor(ud) {
        Some(saved) => (saved, false),
        None => (default_floor(disks, dirs), true),
    };
    let was = ud.meta(SHORT_KEY).ok().flatten().unwrap_or_else(|| CLEAR.to_string());
    let free = dirs.iter().filter_map(|d| disks.free(d)).min();
    let now = match free {
        None if dirs.is_empty() => CLEAR,
        None => UNREADABLE,
        Some(f) if f < floor => SHORT,
        Some(f) if f >= floor.saturating_add(margin(floor)) => CLEAR,
        Some(_) if was == SHORT => SHORT,
        Some(_) => CLEAR,
    };
    ud.keep_short(now == SHORT);
    if was != now {
        if let Err(e) = ud.file().write_blocking(|ud_tx| ud.set_meta(ud_tx, SHORT_KEY, now)) {
            tracing::warn!(target: "room", reason = %format!("{e:#}"), "whether the server is short of space was not kept");
        }
        let (free_text, floor_text) = (size_text(free.unwrap_or(0)), size_text(floor));
        match now {
            SHORT => tracing::warn!(target: "room", free = %free_text, floor = %floor_text, "short of space: users' new Wants wait"),
            UNREADABLE => tracing::warn!(target: "room", "the free space where users' music lands could not be read: not taken as short"),
            _ if was == SHORT => tracing::info!(target: "room", free = %free_text, floor = %floor_text, "space again: users' Wants go"),
            _ => {}
        }
        if was == SHORT {
            super::soulseek::space_back();
        }
    }
    Space { floor, free, short: now == SHORT, default }
}

/// Whether the server is short of space now ([`space`]). Blocking.
pub fn short(ud: &UserData, disks: &dyn Disks, dirs: &[PathBuf]) -> bool {
    space(ud, disks, dirs).short
}

/// What the trashes on the floor's disks hold (AL03.3, Q4): the bytes of every file moved into the trash of an Incoming library or of
/// anyone's own music, not emptied yet; emptying them frees that. Blocking.
pub fn in_the_trash(library: &cratarr_index::serve::library::Library, catalogue: &std::sync::Arc<Catalogue>) -> Result<u64> {
    let cat = catalogue;
    let places = Places::of(&library.kinds(), &cat.folders());
    let folders: Vec<FolderKey> = places.incoming.iter().copied().chain(places.own.iter().map(|(f, _)| *f)).map(FolderKey::of_row).collect();
    cat.trash_bytes(&folders)
}

/// A size as Health says it (AL03.3): in GB from one GB up ("150 GB", "199.9 GB"), else in MB or KB.
pub fn size_text(bytes: u64) -> String {
    let (n, unit) = match bytes {
        b if b >= GB => (b as f64 / GB as f64, "GB"),
        b if b >= 1_000_000 => (b as f64 / 1e6, "MB"),
        b => (b as f64 / 1e3, "KB"),
    };
    let s = format!("{n:.1}");
    format!("{} {unit}", s.strip_suffix(".0").unwrap_or(&s))
}

#[cfg(test)]
mod tests {

    /// RA4: room reads a rule of its own (`FREE_OF_ROOM`), never the backup's (`SHARED_WITH`, where only an original covers a
    /// copy), on the one test of the same bytes both hold: the other file's track, size and time, present, outside any trash.
    #[test]
    fn room_reads_its_own_rule_not_the_backups() {
        use cratarr_catalogue::catalogue_ext::served::FREE_OF_ROOM;
        use cratarr_catalogue::catalogue_ext::served::SHARED_WITH;
        let same = |o: &str, f: &str| format!("{o}.track = {f}.track AND {o}.size = {f}.size AND {o}.mtime = {f}.mtime AND {o}.folder >= 0 AND {o}.gone_at IS NULL AND {o}.trashed IS NULL");
        assert!(SHARED_WITH.contains(&same("o", "f")), "{SHARED_WITH}");
        assert!(FREE_OF_ROOM.contains(&same("g", "f")) && FREE_OF_ROOM.contains(&same("h", "g")), "{FREE_OF_ROOM}");
        assert!(!FREE_OF_ROOM.contains(":kept") && !SHARED_WITH.contains(":main") && !SHARED_WITH.contains(":own"));
        // Found by its head wherever it stands: a move changes its file, never it.
        let found = cratarr_test_utils::code::functions(concat!(env!("CARGO_MANIFEST_DIR"), "/.."), "fn room_rows(&self").unwrap();
        assert_eq!(found.len(), 1, "fn room_rows: {:?}", found.iter().map(|(f, _)| f).collect::<Vec<_>>());
        let body = &found[0].1;
        assert!(body.contains("{FREE_OF_ROOM}") && !body.contains("SHARED_WITH") && !body.contains("shared_copies"), "{body}");
    }
}
