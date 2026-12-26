//! What a device's index was last settled at, kept with the library it is of (decision 0115 point 7): one index made at a time
//! (`Library::device_turn`), by the app (`device_index`); and the artists' pictures as an index asks for them.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock, Weak};

use cratarr_rules::index;

use cratarr_rules::crates::Facts;

/// Each artist's one picture as the artist store keeps it (PIC.1, `records::artists::ArtistInfo::pictures`): what a device's
/// index carries of an artist (PIC.2 in device mode). Whoever makes an index is handed it.
pub trait ArtistPictures: Send + Sync {
    /// The versioned address (PIC.5) of each of these artists (`ar-<n>`) that shows a picture; none for one that shows the stand-in.
    fn addresses(&self, artists: &[String]) -> HashMap<String, String>;
    /// Moves whenever what the store keeps may have changed what an artist shows: a device's index is made again for it, as a
    /// picture moves no row of the catalogue's log (`Settled::stands`).
    fn stamp(&self) -> u64;
}

/// The artist store's pictures as an index is handed them; none with no artist store: every artist shows the stand-in.
pub type Pictures<'a> = Option<&'a dyn ArtistPictures>;

/// Where the artist store's pictures stand: 0 with none. Blocking.
pub fn pictures_stamp(pictures: Pictures) -> u64 {
    pictures.map_or(0, ArtistPictures::stamp)
}

/// What the log was last brought up to: all that can move a row without moving the log. The reading only weakly, so as
/// not to hold on to it, and so its address stays taken: a reading made in the same place would pass for it
/// (`Catalogue::crate_facts_kept`).
#[derive(Debug, Default)]
pub struct Settled {
    pub facts: Weak<Vec<Facts>>,
    pub built: i64,
    pub rev: i64,
    pub libraries: Vec<index::Library>,
    /// Where the artist store's pictures stood (`pictures_stamp`, PIC.2): a picture moves a row with no word in the log.
    pub pictures: u64,
    /// The index settled here, kept (SCENARIOS-S4 S4.1a): a request at the same state sends it and builds nothing.
    pub kept: Option<Arc<Kept>>,
}

/// The index last settled, with its bytes made on their first ask: about 40 MB at 34,000 tracks, one held at a time.
#[derive(Debug)]
pub struct Kept {
    pub index: index::Index,
    /// When it was settled: it is sent for a while only (`device_index::KEEP_FOR`), as what a row says comes from places with no
    /// stamp of their own (a list picked moves a row and nothing else).
    pub at: std::time::Instant,
    /// As `Index::save` writes it. Shared with each answer that sends it, not copied for each (S4.9).
    pub plain: OnceLock<bytes::Bytes>,
    /// The same, gzip.
    pub gzip: OnceLock<bytes::Bytes>,
    /// The sounds of its tracks, as `Sounds::save` writes them.
    pub sounds: OnceLock<bytes::Bytes>,
}

impl Kept {
    pub fn of(index: index::Index) -> Self {
        Self { index, at: std::time::Instant::now(), plain: OnceLock::new(), gzip: OnceLock::new(), sounds: OnceLock::new() }
    }
}

impl Settled {
    /// Whether what was settled is what stands now: no row can differ, and nothing needs building.
    pub fn holds(&self, facts: &Arc<Vec<Facts>>, built: i64, pictures: u64, rev: i64, libraries: &[index::Library]) -> bool {
        self.rev == rev && self.stands(facts, built, pictures, libraries)
    }

    /// `holds`, but for the log: the reading, the build, the artists' pictures and the libraries, which move rows with no word in it.
    pub fn stands(&self, facts: &Arc<Vec<Facts>>, built: i64, pictures: u64, libraries: &[index::Library]) -> bool {
        std::ptr::eq(self.facts.as_ptr(), Arc::as_ptr(facts)) && self.built == built && self.pictures == pictures && self.libraries == libraries
    }
}
