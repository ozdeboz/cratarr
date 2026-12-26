use cratarr_domain::ids::FolderKey;
use cratarr_domain::ids::AccountId;

/// How a heard track ended (decision 0064).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "PlayEnded"))]
#[serde(rename_all = "snake_case")]
pub enum Ended {
    /// Played to its end (or as a Subsonic app counts it: all it tells).
    Finished,
    /// Left for another track.
    Skipped,
    /// Playing stopped on it.
    Stopped,
}

impl Ended {
    pub fn of(s: &str) -> Self {
        match s {
            "skipped" => Ended::Skipped,
            "stopped" => Ended::Stopped,
            _ => Ended::Finished,
        }
    }
}

/// A track heard, as a player tells it (decision 0064): when it started (epoch seconds), how much of it was heard and
/// how long it is, how it ended, whether it counts as a play (0022: the player says), where it sounded and what
/// started it, and the player's own id for the report.
#[derive(Debug, Clone, PartialEq)]
pub struct Heard {
    pub at: i64,
    pub heard_secs: Option<f64>,
    pub length_secs: Option<f64>,
    pub ended: Ended,
    pub counts: bool,
    pub player: Option<String>,
    pub output: Option<String>,
    pub context: Option<String>,
    pub event: Option<String>,
    /// Heard while following another listener (the owner, 2026-10-30): in the history, scrobbled and counted in the
    /// library's play counts, but not in one's own plays (`Annotation::own_count`), which the taste, Discover, Home's
    /// picks and the radio read.
    pub followed: bool,
}

impl Heard {
    /// A counted play and nothing more known (a Subsonic app's scrobble, a player from before 0064).
    pub fn counted(at: i64) -> Self {
        Heard { at, heard_secs: None, length_secs: None, ended: Ended::Finished, counts: true, player: None, output: None, context: None, event: None, followed: false }
    }
}

/// A row of the log, as the history reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct Logged {
    pub song: String,
    pub at: i64,
    pub heard_secs: Option<f64>,
    pub length_secs: Option<f64>,
    pub ended: Ended,
    pub counted: bool,
    pub context: Option<String>,
    /// Heard while following another listener: the history shows it, the taste leaves it out (the owner, 2026-10-30).
    pub followed: bool,
}

/// What an annotation is about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    #[default]
    Song,
    Album,
    Artist,
    /// A playlist by its name (a favourite playlist, as Finamp's hearts; decision 0023).
    Playlist,
    /// A label by its id for life (`la-<n>`, SCENARIOS-DC3 LBL.6): its heart.
    Label,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Annotation {
    /// Every counted play, followed ones too (the owner, 2026-10-30): what the library shows, sorts by and syncs.
    pub play_count: u32,
    /// Epoch seconds.
    pub play_date: Option<i64>,
    /// One's own plays only, none heard while following another listener: what the picks read (Discover, Home's
    /// looks, the radio). Never more than `play_count`.
    pub own_count: u32,
    /// The last of them, epoch seconds.
    pub own_date: Option<i64>,
    /// 0 (none) to 5.
    pub rating: u8,
    /// Epoch seconds, when starred.
    pub starred_at: Option<i64>,
}

impl Annotation {
    /// Two items' data as one, where they turn out to be one thing: plays added up (all and one's own), the later last-played,
    /// the better rating, a star when either has one, the first of two.
    pub fn combined(&self, other: &Annotation) -> Annotation {
        Annotation {
            play_count: self.play_count + other.play_count,
            play_date: self.play_date.max(other.play_date),
            own_count: self.own_count + other.own_count,
            own_date: self.own_date.max(other.own_date),
            rating: self.rating.max(other.rating),
            starred_at: match (self.starred_at, other.starred_at) {
                // A star with no date reads as 0, which says nothing of when.
                (Some(x), Some(y)) if x == 0 || y == 0 => Some(x.max(y)),
                (Some(x), Some(y)) => Some(x.min(y)),
                (x, y) => x.or(y),
            },
        }
    }
}

/// What an import last brought in for one item: the server's values then, so the next import adds only what changed
/// since (decision 0030, amended 2026-10-15).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Imported {
    /// The server's id of the item it came from.
    pub server_item: Option<String>,
    pub plays: u32,
    /// Epoch seconds.
    pub played: Option<i64>,
    pub starred: bool,
    pub rating: u8,
}

/// What an import's undo took back (decision 0067): the plays, the stars and ratings, of how many items it had brought.
#[derive(Debug, Default, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "ImportUndone"))]
#[cfg_attr(test, ts(export))]
pub struct Undone {
    pub items: usize,
    pub plays: u64,
    pub unstarred: usize,
    pub unrated: usize,
}

/// Whose import: the Cratarr account it goes into, the source (its id in the settings) and the account on the server.
#[derive(Debug, Clone, Copy)]
pub struct ImportKey<'a> {
    pub account: &'a AccountId,
    pub source: &'a str,
    pub server_user: &'a str,
}

/// One item's change from an import.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportChange {
    pub kind: Kind,
    pub item: String,
    /// Songs: the persistent id, so the record follows the song when the catalogue renumbers its tracks.
    pub pid: Option<String>,
    /// Plays to add; for a song on its album and artists too, as a play is counted (`count_play`).
    pub add_plays: u32,
    /// Last played, kept when later than the one there.
    pub played: Option<i64>,
    pub album: Option<String>,
    pub artists: Vec<String>,
    /// Star (with when, else now) or unstar.
    pub star: Option<(bool, Option<i64>)>,
    pub rating: Option<u8>,
    /// What the server said, kept for the next import.
    pub now: Imported,
}

/// An Incoming album promoted (kept into Music) or rejected (deleted) by its id: what was done, and the key that
/// undoes it (Incoming's own undo, decision 0026).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Review {
    /// The album id it was asked by (its Incoming id).
    pub album: String,
    /// The catalogue folder of the copy that waited: a later copy of the record, elsewhere, is not reviewed by this (Q24).
    pub folder: FolderKey,
    /// "promoted" or "rejected".
    pub state: String,
    /// Epoch seconds.
    pub at: i64,
    /// `None` while a Keep waits for its conversion.
    pub undo: Option<String>,
    pub name: String,
    pub album_artist: String,
}

/// The `folder` of what was kept by record before a record had copies: it goes for every copy.
pub const NO_FOLDER: i64 = -1;

/// An import's rows (`imported`), in one order: what it brought of each item, as an undo reads it.
pub type ImportedRow = (String, String, i64, bool, i64);
