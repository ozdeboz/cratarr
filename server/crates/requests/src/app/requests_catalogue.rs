//! Requests's methods on the catalogue, as an extension trait the move made.

use cratarr_core::db::file::CatalogueTx;
use cratarr_domain::ids::FolderKey;
use anyhow::Result;
use cratarr_store::catalogue::Catalogue;
use cratarr_discography::discography_catalogue::records::Went;
use cratarr_discography::discography_catalogue::records::went_in;

/// What requests asks of the catalogue.
pub trait RequestsCatalogue {
    /// How these records' files went (U7, T8): each file of their tracks, where it lies and when it came there, went (`gone_at`) or
    /// went into a trash (its token's time); and each of their tracks retired since, where its last file lay and when that went, as
    /// kept as it retired (`was_folder`, `was_gone`; else when it retired). A file gone a while holds its record for its day, then
    /// retires: what is read after is the track's. A record retired as its tracks moved on to other records (a retag: its files are
    /// another record's), each folder they lay in, gone then (RF4: `records.was_folders`, `was_gone`). By record; a record with none
    /// of these is not in the answer. On a reader. Blocking.
    fn went_of(&self, records: &[i64]) -> Result<std::collections::HashMap<i64, Vec<Went>>>;

    /// COU.18 (T-COU-17): a file Cratarr places into a record's copy (a fetched track, a better copy), said before it appears under
    /// its name: its path, its record, the track it was fetched for where the record has one, and its place on that record's list. It
    /// takes that track at its first read (as a handover), and pairs at that place while it is as placed (WM.25 (e)): its size and
    /// time as first read. Blocking.
    fn place_file(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, record: i64, track: Option<i64>, place: (u32, u32)) -> Result<()>;
}

impl RequestsCatalogue for Catalogue {
    fn went_of(&self, records: &[i64]) -> Result<std::collections::HashMap<i64, Vec<Went>>> {
        went_in(&*self.reader()?, records)
    }

    fn place_file(&self, tx: &CatalogueTx, folder: FolderKey, rel: &str, record: i64, track: Option<i64>, place: (u32, u32)) -> Result<()> {
        // SE1: the placement and its handover together, in one transaction.
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        cratarr_catalogue::placements::file_placed(tx, cratarr_domain::ids::FolderId::from_raw(folder.number()), rel, record, track, place)
    }
}
