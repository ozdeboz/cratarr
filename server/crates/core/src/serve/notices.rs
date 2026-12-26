//! "The library changed" as the owners below the served library tell it (OWN-1, code shape's cuts: "the library changed", "a
//! label's list read"): one notifier, set-shaped; the served library implements it above, the composition root wires it.

use std::path::PathBuf;

use crate::run::job::Builder;

/// What an owner tells the served library: its files changed, files it wrote itself, labels whose list read ended; and the cover
/// stamp a cover's change asks back.
pub trait Notices: Send + Sync {
    /// The catalogue's files changed: the library built again, whether it changed. Blocking.
    fn library_changed(&self, by: Builder) -> anyhow::Result<bool>;
    /// Files Cratarr wrote itself, read again now and the library built from them; where that fails, the next pass reads them.
    /// Blocking.
    fn files_written(&self, by: Builder, paths: &[PathBuf]);
    /// Labels whose list read ended, whatever each found: their views owed to the change log and told now. Blocking.
    fn label_lists_ended(&self, labels: &[i64]);
    /// Artists whose list read ended, whatever each found (SCENARIOS-DC3 LVA.4): their views owed to the change log and told now.
    /// Blocking.
    fn artist_lists_ended(&self, artists: &[cratarr_domain::ids::ArtistId]);
    /// A record's cover stamp as the served library shows it now (`album`: its id on the wire; none: no cover), once its change was
    /// told: what a cover's Change answers (0.9.7's stamps, OWN-1 S4). Blocking.
    fn cover_stamp(&self, album: &str) -> Option<String>;
}

/// What follows the catalogue's tracks, written in the catalogue's own transaction where tracks retire or come back (OWN-1;
/// decision 0115 point 4, one unit of work over both owners; code shape's cut "the catalogue's write returns what changed"):
/// another owner's write, attached at the top, so the catalogue writes none of it itself.
pub trait TracksFollowed: Send + Sync {
    /// Tracks retired or came back in `tx`, at `now`: what follows them is written in it. Blocking.
    fn tracks_changed(&self, tx: &rusqlite::Connection, now: i64) -> rusqlite::Result<()>;
}

/// What follows the catalogue's files to their new keys (a folder's row and the path in it), told after the catalogue's own commit
/// (OWN-1 S4; code shape's cut "a notice through core"): the visuals' signals, attached by the analyses' open step, so the catalogue
/// names nothing of the analyses. Best effort: what fails to follow is worked out again.
pub trait FilesFollowed: Send + Sync {
    /// Files moved (from, to): what was kept by each first key is kept by its second now.
    fn files_moved(&self, moves: &[(FileKey, FileKey)]);
    /// Files copied (original, copy): each copy keeps what its original keeps.
    fn files_copied(&self, copies: &[(FileKey, FileKey)]);
}

/// A file's key as the catalogue keeps it: its folder's row and the path in it.
pub type FileKey = (i64, String);

/// The folder the playlists' lines are made from (the lowest in use, where there is a Music folder at all), as the Library
/// tells its change, before and after (OWN-1; the owner's decision A, code shape's cut "the folders changed"): the
/// playlists' own holder opens their stores over it, the Library none.
pub trait LinesFolder: Send + Sync {
    /// The lines folder was `before` and is `after` now (`None`: no Music folder); told once with `before` none when first
    /// attached. Done once the stores over `after` are open.
    fn lines_folder_changed<'a>(&'a self, before: Option<&'a str>, after: Option<&'a str>) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>>;
}

/// Playlists 0.15 knew by their key, each by its id now (decision 0101), told once at the start as the top wires it (OWN-1 S4; code
/// shape's cut "a notice through core"): what another owner kept by a playlist's key follows it to its id, Crates' suggestions.
pub trait PlaylistsMoved: Send + Sync {
    /// `moved`: each playlist's owner (none: the first administrator), the name it was known by and its id. How many followed with
    /// anything; what failed is said and left.
    fn playlists_moved<'a>(&'a self, moved: &'a [(Option<String>, String, String)]) -> std::pin::Pin<Box<dyn std::future::Future<Output = usize> + Send + 'a>>;
}
