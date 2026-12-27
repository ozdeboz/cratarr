//! `incoming`'s Lidarr view and connection, in base: Lidarr as the Settings page shows it, and a connection with its
//! client, as base's settings make them. And what Incoming answers the Library page's list and its moves between libraries:
//! its list, its queue's jobs, a Keep's, a copy's, a move's, a Replace's and a Delete's previews and results (OWN-1 S2: the
//! list and its moves are Libraries', which ask them of Incoming through base). `incoming` re-exports them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use cratarr_core::app::error::ToggleError;

use cratarr_store::settings;

/// Lidarr on the Settings page. The key is never sent.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct LidarrView {
    pub url: String,
    pub key_set: bool,
    /// Switched on; off, not asked.
    pub enabled: bool,
    /// What Discover's Want adds an album with (`settings::LidarrConfig`); none: as the artists Lidarr has.
    pub quality_profile: Option<i64>,
    pub metadata_profile: Option<i64>,
    pub root_folder: Option<String>,
    /// Lidarr's version when it answered.
    pub version: Option<String>,
    pub error: Option<String>,
}

/// A Lidarr connection and its client (`None` when the key cannot be used in a header).
pub type LidarrPair = (Option<settings::LidarrConfig>, Option<cratarr_fetchers::lidarr::Lidarr>);

pub fn lidarr_pair(cfg: Option<settings::LidarrConfig>) -> LidarrPair {
    // Switched off: kept, not used.
    let client = cfg.as_ref().filter(|c| c.enabled).and_then(|c| match cratarr_fetchers::lidarr::Lidarr::new(&c.url, &c.api_key) {
        Ok(l) => Some(l),
        Err(e) => {
            tracing::warn!("Lidarr: {e:#}");
            None
        }
    });
    (cfg, client)
}

/// Lidarr as the page sees it: its address, whether a key is saved, and whether it answers.
pub(super) async fn lidarr_view(cfg: Option<&settings::LidarrConfig>, client: Option<cratarr_fetchers::lidarr::Lidarr>) -> Option<LidarrView> {
    let cfg = cfg?;
    let (version, error) = match client {
        _ if !cfg.enabled => (None, None),
        Some(l) => match l.version().await {
            Ok(v) => (Some(v), None),
            Err(e) => (None, Some(format!("{e:#}"))),
        },
        None => (None, Some("the API key is not usable".into())),
    };
    Some(LidarrView {
        url: cfg.url.clone(),
        key_set: !cfg.api_key.is_empty(),
        enabled: cfg.enabled,
        quality_profile: cfg.quality_profile,
        metadata_profile: cfg.metadata_profile,
        root_folder: cfg.root_folder.clone(),
        version,
        error,
    })
}

// ---- Incoming's list and a Keep's, a copy's and a Delete's previews and results

/// What Keep would do with an album, for the page to show before asking.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct KeepPreview {
    pub title: String,
    /// The album's new folder in its target library, when it can be named.
    pub folder: Option<String>,
    /// How many files move (music and others).
    pub files: usize,
    /// Why Keep cannot go ahead as it is (`needs_year`: the page asks for the year and tries again).
    pub refused: Option<KeepRefused>,
    /// Lossless files above the target's quality limit, converted first (Keep then waits in the queue).
    pub convert: usize,
    /// The layout the plan names where the library neither saved one nor follows one (PL1: none to infer): Keep is the yes that
    /// saves it as the library's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub layout: Option<String>,
    /// Whether a Lidarr is set, to be told to stop fetching the album; without one it may fetch it again.
    pub acquisition: bool,
    /// A copy (C40): the album stays where it is, and the copied files are all that is written.
    pub copy: bool,
    /// The copy's own folder in its library, as this preview read it (RF10): Copy to's tap carries it back, so it takes the copy its
    /// sheet showed.
    pub from_dir: Option<String>,
}

/// What Copy to's sheet showed (RF10, the review of runs 11 and 12, RA10; the owner's "writes nothing the sheet doesn't show"): the
/// copy's folder where it goes, how many files it writes, and the copy's own folder in its library (`KeepPreview::from_dir`). Its tap
/// carries it, and is refused where the copy would now be anything else (`copying`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopySheet {
    pub folder: String,
    pub files: usize,
    pub from_dir: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum KeepRefused {
    NeedsYear,
    /// Another reason, said as is.
    Other(String),
    /// The target library's layout is still being learnt (PL1): a Keep waits for it in the queue, its words said.
    Learning(String),
}

impl From<KeepRefused> for ToggleError {
    fn from(r: KeepRefused) -> Self {
        match r {
            KeepRefused::NeedsYear => ToggleError::Refused("the album's year is not known".into()),
            KeepRefused::Other(why) | KeepRefused::Learning(why) => ToggleError::Refused(why),
        }
    }
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct KeepResult {
    /// Pass to undo; `None` while queued (the job has it once done).
    pub undo: Option<String>,
    pub title: String,
    pub folder: String,
    /// Waiting for its hi-res files to be converted first.
    pub queued: bool,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct DeleteResult {
    /// Pass to undo.
    pub undo: String,
    pub title: String,
}

/// One source's incoming library, newest first. `supported` is false when the source cannot list albums at all.
#[derive(Debug, Clone, Serialize)]
pub struct IncomingSourceView {
    pub id: String,
    pub label: String,
    pub supported: bool,
    pub albums: Vec<cratarr_core::source::Album>,
    pub error: Option<String>,
    /// When this list was read from the source, epoch seconds. Lists are kept and refreshed in the background,
    /// because reading one can take the source many seconds.
    pub as_of: i64,
    /// The albums Cratarr can delete: it sees their folder and can write there.
    pub deletable: Vec<String>,
    /// Per album id, what it lacks of what the library requires (the owner, 2026-10-24: marked before Keep).
    pub lacks: BTreeMap<String, Vec<&'static str>>,
    /// The libraries it was read from (the filter's library switches).
    pub libraries: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct IncomingView {
    pub sources: Vec<IncomingSourceView>,
    /// How long a deleted album stays in the trash.
    pub trash_days: u32,
    /// The name of the library Keep and Replace put albums in (the Music library's, as its server calls it).
    pub music: Option<String>,
}

// ---- A Replace's preview and its sheet

/// What Replace would do with an album, for the page to show before asking.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct ReplacePreview {
    pub title: String,
    /// The album it replaces (its folder, in its main library).
    pub old: String,
    /// Where the new album goes in that library, when it can go ahead.
    pub folder: Option<String>,
    /// Old tracks the new files take over.
    pub tracks: usize,
    /// New tracks the old album does not have.
    pub added: usize,
    pub refused: Option<ReplaceRefused>,
    /// Lossless files above that library's quality limit, converted first (Replace then waits in the queue).
    pub convert: usize,
    /// Whether a Lidarr is set, to be told to stop fetching the album; without one it may fetch it again.
    pub acquisition: bool,
    /// Both covers, side by side for the choice (0.9.5): the old album's and the new copy's.
    pub covers: ReplaceCovers,
    /// How the new copy's tags differ from the old album's, the differences only (0.9.7, the owner): album-wide
    /// once (`track` none), else by track.
    pub diff: Vec<TagDiff>,
    /// What the new copy lacks that the album had ("Year", "MusicBrainz ids", "4 fewer tags").
    pub lost: Vec<String>,
    /// How many files it writes: every file of the new copy, music and others (RY01's sheet says it, as Copy to's does).
    pub files: usize,
    /// The new copy's library: someone's own music for a Replace from it (RY01), whose copy it is; else its Incoming library.
    pub from: Option<String>,
    /// The own copy's folder in its library, as this preview read it (RY01; RF10, the review of runs 11 and 12, RA9): its tap carries it
    /// back, so it takes the copy its sheet showed, of two in one library. None for Replace from Incoming.
    pub from_dir: Option<String>,
}

impl ReplacePreview {
    /// A Replace from someone's own copy refused before its plan (RY01): that copy is not the one offered, and why.
    pub fn refused_from_copy(title: String, old: String, from: String, why: String) -> Self {
        ReplacePreview {
            title,
            old,
            folder: None,
            tracks: 0,
            added: 0,
            refused: Some(ReplaceRefused::Other(why)),
            convert: 0,
            acquisition: false,
            covers: ReplaceCovers::default(),
            diff: Vec::new(),
            lost: Vec::new(),
            files: 0,
            from: Some(from),
            from_dir: None,
        }
    }
}

/// What the sheet of a Replace from someone's own copy showed (RY01, OQ-G), carried by its tap: the plan made at the tap must show
/// the same, or it is refused as changed since.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaceSheet {
    pub folder: String,
    pub tracks: usize,
    pub added: usize,
    pub files: usize,
}

/// A tag the new copy has otherwise (0.9.7).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct TagDiff {
    /// The new file's name; none where every track differs alike (the album's year, genre, artist).
    pub track: Option<String>,
    pub field: String,
    pub old: Option<String>,
    pub new: Option<String>,
}

/// The two covers Replace chooses between (0.9.5): `keep` the old album's, or take the `new` copy's.
#[derive(Debug, Default, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct ReplaceCovers {
    pub current: Option<String>,
    pub new: Option<String>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum ReplaceRefused {
    /// The page asks for the year and tries again.
    NeedsYear,
    /// The main library's layout is still being learnt (PL1): a Replace waits for it in the queue, its words said.
    Learning(String),
    /// Old tracks without a match, by title.
    Unmatched(Vec<String>),
    /// Another reason, said as is.
    Other(String),
}

// ---- The queue's jobs

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "JobAction"))]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Keep,
    Replace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "ConversionState"))]
#[serde(rename_all = "snake_case")]
pub enum State {
    Waiting,
    Converting,
    Done,
    Failed,
}

/// A job as the page sees it.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, rename = "Job"))]
pub struct JobView {
    pub id: u64,
    pub source: String,
    pub album_id: String,
    pub title: String,
    pub action: Action,
    pub state: State,
    pub done: usize,
    /// How far the file being converted is, 0 to 1.
    pub part: f32,
    pub total: usize,
    /// The album's folder in Music.
    pub folder: String,
    /// The library it moves into (`source/library`), where known.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub library: Option<String>,
    /// The library it comes from: which of a record's copies this is.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub from: Option<String>,
    /// Its catalogue folder and its folder there, which tell two folders of one library apart. Not the page's.
    #[serde(skip)]
    pub place: (i64, String),
    /// Once done: pass to undo.
    pub undo: Option<String>,
    /// Once failed: why. While it waits for something of its own (a good copy of a damaged track, a layout still learnt): for what.
    pub why: Option<String>,
    /// Who queued it (G8): the account; none for one the server queued. A user is sent their own alone (`incoming::shown_jobs`).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub by: Option<String>,
}

impl JobView {
    /// Whether it is yet to finish.
    pub fn at_work(&self) -> bool {
        matches!(self.state, State::Waiting | State::Converting)
    }

    /// A Keep of this copy being converted, for what reads the queue.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn converting(id: u64, source: &str, album: &str, from: &str, folder: cratarr_domain::ids::FolderKey, dir: &str) -> Self {
        JobView {
            id,
            source: source.into(),
            album_id: album.into(),
            title: album.into(),
            action: Action::Keep,
            state: State::Converting,
            done: 0,
            part: 0.0,
            total: 1,
            folder: dir.into(),
            library: None,
            from: Some(from.into()),
            place: (folder.number(), dir.into()),
            undo: None,
            why: None,
            by: None,
        }
    }

    /// That job, done.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn done(self) -> Self {
        JobView { state: State::Done, ..self }
    }
}

// ---- Incoming, as the Library page asks it

/// A future Incoming hands back, as the Library page's list and moves await it (inside the HTTP handlers: `Send`).
pub type Asked<'a, T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + Send + 'a>>;

/// Incoming, as the Library page's one list and its moves between libraries ask it (OWN-1 S2, a port in base: the list and its
/// moves are Libraries', the files' moves and Incoming's own list Incoming's). Incoming's service implements it, each as its own
/// method of that name; the app hands it to the Library's records.
pub trait Incoming: Send + Sync {
    /// Every server with Incoming libraries (or only `want`), their albums newest first. Read-only.
    fn list<'a>(&'a self, want: Option<&'a str>) -> Asked<'a, IncomingView>;
    /// That list with the entries of `album` alone.
    fn list_of<'a>(&'a self, want: Option<&'a str>, album: &'a str) -> Asked<'a, IncomingView>;
    /// The kept libraries whose albums can be deleted, by server and library id.
    fn kept_deletable(&self) -> Asked<'_, std::collections::HashSet<(String, String)>>;
    /// The conversion queue as the page sees it.
    fn jobs(&self) -> Vec<JobView>;
    /// Who asked for each approved request's record.
    fn requesters(&self) -> Asked<'_, std::sync::Arc<std::collections::HashMap<i64, cratarr_domain::request::Requester>>>;
    /// Whether a copy from folder `from` into folder `to` shares its blocks (C38's probe). Blocking.
    fn shares(&self, from: &std::path::Path, to: &std::path::Path) -> bool;
    /// A copy of `album` into library `to`, the copy its sheet showed.
    fn copy_album<'a>(&'a self, source_id: &'a str, album: cratarr_core::source::Album, to: &'a str, year: Option<&'a str>, sheet: Option<&'a CopySheet>, acting: &'a cratarr_domain::serve::who::Acting) -> Asked<'a, Result<KeepResult, ToggleError>>;
    /// What that copy would do.
    fn copy_preview<'a>(&'a self, source_id: &'a str, album: cratarr_core::source::Album, to: &'a str, year: Option<&'a str>) -> Asked<'a, Result<KeepPreview, ToggleError>>;
    /// A move of `album` into library `to`.
    fn move_album<'a>(&'a self, source_id: &'a str, album: cratarr_core::source::Album, to: &'a str, year: Option<&'a str>, acting: &'a cratarr_domain::serve::who::Acting) -> Asked<'a, Result<KeepResult, ToggleError>>;
    /// What that move would do.
    fn move_preview<'a>(&'a self, source_id: &'a str, album: cratarr_core::source::Album, to: &'a str, year: Option<&'a str>) -> Asked<'a, Result<KeepPreview, ToggleError>>;
    /// A Replace of an Incoming copy (decision 0013).
    #[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
    fn replace<'a>(&'a self, source_id: &'a str, album_id: &'a str, from: Option<&'a str>, to: Option<&'a str>, year: Option<&'a str>, keep: bool, carry: bool, acting: &'a cratarr_domain::serve::who::Acting) -> Asked<'a, Result<KeepResult, ToggleError>>;
    /// What that Replace would do.
    fn replace_preview<'a>(&'a self, source_id: &'a str, album_id: &'a str, from: Option<&'a str>, to: Option<&'a str>, year: Option<&'a str>) -> Asked<'a, Result<ReplacePreview, ToggleError>>;
    /// A Replace from someone's own copy (RY01), of the main library's `main`, as its sheet showed.
    fn replace_from_copy<'a>(&'a self, source_id: &'a str, album: cratarr_core::source::Album, main: (i64, String), year: Option<&'a str>, sheet: &'a ReplaceSheet, acting: &'a cratarr_domain::serve::who::Acting) -> Asked<'a, Result<KeepResult, ToggleError>>;
    /// What that Replace would do.
    fn replace_from_copy_preview<'a>(&'a self, source_id: &'a str, album: cratarr_core::source::Album, main: (i64, String), year: Option<&'a str>) -> Asked<'a, Result<ReplacePreview, ToggleError>>;
    /// A listed copy deleted, into its library's trash.
    fn delete_listed<'a>(&'a self, source_id: &'a str, album: cratarr_core::source::Album, acting: &'a cratarr_domain::serve::who::Acting) -> Asked<'a, Result<DeleteResult, ToggleError>>;
}
