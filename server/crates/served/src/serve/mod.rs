//! Cratarr as an OpenSubsonic server (decision 0030): the library the API shows, its ids, who may log in, and the
//! `/rest` endpoints. Copied and translated code keeps a notice naming where it came from.

use cratarr_index::serve::library;
pub mod error_body;

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;

use cratarr_catalogue::serve::served_catalogue::ServedCatalogue;
use cratarr_store::catalogue::Catalogue;
use cratarr_store::userdata::UserData;

/// New analyses alone build the library again at most this often (s): the analyser works through new albums a few
/// tracks a minute, and each full build is seconds of work and a full pass of the catalogue's file (2026-10-17: six
/// builds for four albums). Changed songs build at the next check.
pub const ANALYSES_EVERY: i64 = 600;

pub struct Serve {
    /// Cratarr's data folder, left out of the folders offered as libraries.
    pub data_dir: Option<PathBuf>,
    pub library: Arc<library::Library>,
    pub userdata: Arc<UserData>,
    /// Who may sign in and who is who: the users, their devices, the directory, the failed tries.
    pub accounts: Arc<cratarr_accounts::serve::accounts::Accounts>,
    /// The catalogue, which the top opened before this server (`open_with`).
    pub catalogue: Arc<Catalogue>,
    /// Its journal: the saved queues' rows, the runner's, SE's ledger (`Made`).
    pub journal: Arc<cratarr_store::journal::Journal>,
    /// Its App's outside services (`Made`): every question to an outside source asked by this server's work goes by them, its own turns
    /// and clients, never another server's in the process.
    pub outside: Arc<cratarr_outside::app::outside::Outside>,
}

/// What the top does for an account new here, from the directory or made by hand (0101 point 6): told the data folder, the user data
/// and the catalogue it writes in, and the account's name, once, as it is made.
pub type NewAccount = Arc<dyn Fn(Option<&std::path::Path>, &UserData, &Catalogue, &str) + Send + Sync>;

/// What the top opened and made before the server, which holds it (decision 0115 point 7).
pub struct Made {
    /// The catalogue, open already.
    pub catalogue: Arc<Catalogue>,
    /// Its albums' gains reader: the analyses' owner's, which stands above this server (OWN-1).
    pub gains: Arc<dyn cratarr_core::gains::AlbumGains>,
    /// The App's outside services (G4's seam: each service's turn and kept client, and the transport its questions go out by), or a
    /// test's fake.
    pub outside: Arc<cratarr_outside::app::outside::Outside>,
    /// The journal, open already: the server's one, and the app's.
    pub journal: Arc<cratarr_store::journal::Journal>,
    /// What the top does for an account new here (decision 0115 point 6).
    pub new_account: NewAccount,
}

impl Serve {
    /// The databases and logins in the data folder (`None`: in memory). Logins from `CRATARR_SUBSONIC_USER` and
    /// `CRATARR_SUBSONIC_PASSWORD` are added (or their password set) at start.
    /// `userdata`: the user data file's open steps, as the top lists them (`open_steps`).
    pub fn open_with(data_dir: Option<&std::path::Path>, env: &dyn Fn(&str) -> Option<String>, userdata: &[cratarr_core::db::step::Step], made: Made) -> Result<Arc<Self>> {
        let Made { catalogue, gains, outside, journal, new_account } = made;
        let library = Arc::new(library::Library::open(data_dir.map(|d| d.join("library.sqlite")).as_deref())?);
        let userdata = Arc::new(UserData::open_with(data_dir.map(|d| d.join("userdata.sqlite")).as_deref(), userdata)?);
        let data_dir = data_dir.map(std::path::Path::to_path_buf);
        let (dir, ud, cat) = (data_dir.clone(), userdata.clone(), catalogue.clone());
        let told = Arc::new(move |account: &str| new_account(dir.as_deref(), &ud, &cat, account));
        let accounts = Arc::new(cratarr_accounts::serve::accounts::Accounts::open(data_dir.as_deref(), env, told)?);
        // A track's row file, for its playlist line (`Catalogue::row_line`): this library's, held weakly as the catalogue is held.
        let rows = Arc::downgrade(&library);
        catalogue.attach_row_of(move |track| rows.upgrade()?.file_of(&cratarr_rules::ids::song(track.number())).ok().flatten());
        // The served rows' albums' gains, read by the analyses' owner (OWN-1's cut: it stands above the catalogue).
        catalogue.attach_gains(gains);
        // CN4: its Bandcamp reads keep each page's count in this server's catalogue.
        outside.keep_pages(Arc::new(cratarr_discography::discography_catalogue::bandcamp_pages::Pages(catalogue.clone())));
        Ok(Arc::new(Self {
            data_dir,
            library,
            userdata,
            accounts,
            catalogue,
            journal,
            outside,
        }))
    }

    /// The catalogue.
    pub fn catalogue(&self) -> &Arc<Catalogue> {
        &self.catalogue
    }
}

/// What `GET /api/health` answers (TYPED-CONTRACT-T1 rank 16), open to anyone: that Cratarr answers, which install it is, its
/// page's build (`web`, decision 0085), whether it is short of space (AL03: a flag alone) and whether the crate facts are
/// built yet (SCENARIOS-S3.1).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct Health {
    pub status: &'static str,
    pub instance: Option<String>,
    #[cfg_attr(any(test, feature = "test-utils"), ts(type = "unknown"))]
    pub web: Option<serde_json::Value>,
    pub short_of_space: bool,
    pub facts: bool,
}

/// The tests' helpers, shared with those moved up out of this file (`served_tests_*`; test-utils for the crates above).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use std::path::Path;
    use std::sync::Arc;

    use super::Serve;
    use cratarr_store::catalogue::Catalogue;
    use super::*;
    use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueTracks};

    /// What a test's server on the data folder `data_dir` is made of over `catalogue`: outside services of its own, the folder's journal (in
    /// memory without a folder), no album's gains read, nothing done for a new
    /// account. A test names what it makes itself (`Made { outside: Outside::faked(fake), ..made(data_dir, catalogue) }`).
    pub fn made(data_dir: Option<&Path>, catalogue: Arc<Catalogue>) -> Made {
        let journal = Arc::new(cratarr_store::journal::Journal::open(data_dir.map(|d| d.join("journal.sqlite")).as_deref()).unwrap());
        Made { catalogue, gains: cratarr_core::gains::testing::none(), outside: cratarr_outside::app::outside::Outside::new(), journal, new_account: Arc::new(|_, _, _, _| {}) }
    }

    /// These files, (path, title), of one album, as the catalogue holds them once read and identified.
    pub fn add(cat: &Catalogue, root: &Path, folder: i64, files: &[(&str, &str)]) {
        for (rel, _) in files {
            std::fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
            std::fs::write(root.join(rel), rel).unwrap();
        }
        cat.walk_all();
        cat.pretend_read_for_tests();
        for (rel, title) in files {
            cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(folder), rel, &[("album", "Album"), ("albumartist", "Artist"), ("title", title)]);
        }
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
    }

    impl Serve {
        /// Tests: `open_on` the data folder's own catalogue (in memory without a folder), opened as the top opens it.
        pub fn open(data_dir: Option<&std::path::Path>, env: &dyn Fn(&str) -> Option<String>) -> Result<Arc<Self>> {
            let file = data_dir.map(|d| d.join("catalogue.sqlite"));
            Self::open_on(data_dir, env, cratarr_discography::discography_catalogue::open_steps::testing::open_as_top(file.as_deref()))
        }

        /// Tests: a server over the catalogue `catalogue`, the rest of what the top makes a test's own (`made`).
        pub fn open_on(data_dir: Option<&std::path::Path>, env: &dyn Fn(&str) -> Option<String>, catalogue: Arc<Catalogue>) -> Result<Arc<Self>> {
            Self::open_made(data_dir, env, made(data_dir, catalogue))
        }

        /// Tests: `open_with` the user data file's open steps as the top lists them (`open_steps::for_tests`), holding `made`.
        pub fn open_made(data_dir: Option<&std::path::Path>, env: &dyn Fn(&str) -> Option<String>, made: Made) -> Result<Arc<Self>> {
            Self::open_with(data_dir, env, &cratarr_store::userdata::open_steps::testing::for_tests(), made)
        }
    }
}

#[cfg(test)]
mod tests {
    /// GOTO.S7 (a): no track answer is missed. Every `Serialize` struct of the server's crates with a track's shape (an `album_id`
    /// beside a `name` or a `title`) carries `album_type` and `album_secondary`, so a track's Go to names its record's type
    /// (GOTO.S1); the shapes that are no track are listed here, each with why. Red first: the answers GOTO's round 2 left (search,
    /// Home, works, the player, Play On's queues) carry none.
    #[test]
    fn no_track_answer_is_missed() {
        // Shapes with an album id and a name that are no track, by name, and why.
        const NO_TRACK: [(&str, &str); 6] = [
            ("AlbumRef", "an album's cover"),
            ("Album", "an album, its own type its `type`"),
            ("AlbumView", "an album's view, its own type its `type`"),
            ("JobView", "a conversion at work on a copy, no track"),
            ("Track", "Spotify's own track (requests/spotify): its album Spotify's, no record of Cratarr's"),
            ("Song", "OpenSubsonic's song, its standard's shape (its album's own `/getAlbum` says the type)"),
        ];
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut missed: Vec<String> = Vec::new();
        // Every crate's production code, the module tree's (`code::walk`).
        for (path, code) in cratarr_test_utils::code::walk(&crates).unwrap() {
            for part in code.split("#[derive(").skip(1) {
                let derive = part.split(')').next().unwrap_or("");
                if !derive.contains("Serialize") {
                    continue;
                }
                let Some(body) = part.split_once("pub struct ").map(|(_, b)| b) else { continue };
                let name = body.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
                let Some(fields) = body.split_once('{').map(|(_, f)| f.split("\n}").next().unwrap_or("")) else { continue };
                let has = |f: &str| fields.contains(&format!("pub {f}:"));
                if has("album_id") && (has("name") || has("title")) && !(has("album_type") && has("album_secondary")) && !NO_TRACK.iter().any(|(n, _)| *n == name) {
                    missed.push(format!("{} {name}", path.display()));
                }
            }
        }
        missed.sort();
        assert!(missed.is_empty(), "track answers without their record's type: {missed:#?}");
    }
}

/// An album's whole release as the missing-tracks check kept it (`app::incomplete::Incomplete`, JSON): its track count,
/// and its length and longest track where known.
pub fn whole_of(found: &str) -> Option<library::Whole> {
    #[derive(serde::Deserialize)]
    struct Found {
        of: usize,
        #[serde(default)]
        length_ms: Option<u64>,
        #[serde(default)]
        longest_ms: Option<u64>,
    }
    let f: Found = serde_json::from_str(found).ok()?;
    Some(library::Whole { tracks: f.of, duration_ms: f.length_ms, longest_ms: f.longest_ms })
}
