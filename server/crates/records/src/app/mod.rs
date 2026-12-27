//! The app's records (SP2-MOVE-NIGHT.md): discovery, references, labels, classical, Discogs, artists, works and their
//! kin. The app's other parts are below it and above it.


pub mod artists;
pub mod discover;
pub mod editions;
pub mod beyond;
pub mod bandcamp_credit;
pub mod labels;
pub mod open_link;
pub mod references;
pub mod references_door;
pub mod discogs_facts;
pub mod related;
pub mod originals;
pub mod works;
pub mod classical;
pub mod discogs;
pub mod cover_cache;
pub mod track_fetch_records;
pub mod records_host;
#[cfg(any(test, feature = "test-utils"))]
pub mod busy_reads;
pub mod covers;
pub mod harvest;
pub mod incomplete;
pub mod matching;
pub mod records_catalogue;
pub mod records_data;
pub mod records_library;
pub mod reader;
pub mod words;
