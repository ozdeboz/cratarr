//! The albums' gains as the served rows read them (OWN-1, code shape's cut "the rows' gains through a reader handed in"): the
//! analyses' owner answers them, attached from above, so the catalogue names nothing of the analyses.

use std::collections::HashMap;

use cratarr_domain::ids::FolderKey;

/// Albums' gain and peak by album directory (an album is a folder of files, as the served library counts it): only where every
/// track of the directory has a whole analysis, so a half-analysed album has none yet.
pub trait AlbumGains: Send + Sync {
    /// Every album's in `folder`, or only those right in `dir` where given; read on `db`, the catalogue's connection the rows are
    /// read on, so the analyses match the files as they are then. Blocking.
    fn album_gains(&self, db: &rusqlite::Connection, folder: FolderKey, dir: Option<&str>) -> anyhow::Result<HashMap<String, (f32, f32)>>;
}

/// Test support, for the tests of every crate above.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    /// A reader of no album's gains, for a test's server to attach its catalogue with. The analyses' own reader stands above most
    /// crates: a test that reads album gains attaches it itself, before the server does (`Catalogue::attach_gains`, the first kept).
    pub fn none() -> std::sync::Arc<dyn AlbumGains> {
        struct NoGains;
        impl AlbumGains for NoGains {
            fn album_gains(&self, _: &rusqlite::Connection, _: FolderKey, _: Option<&str>) -> anyhow::Result<HashMap<String, (f32, f32)>> {
                Ok(HashMap::new())
            }
        }
        std::sync::Arc::new(NoGains)
    }
}
