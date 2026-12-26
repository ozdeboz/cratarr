//! Records's methods on the catalogue, as an extension trait the move made.
mod editions;
pub(crate) mod records;
use cratarr_domain::ids::ArtistId;

use anyhow::Result;

use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_store::catalogue::Catalogue;
use cratarr_domain::artist_rows as rules;
use cratarr_discography::discography_catalogue::artist_rows::ArtistRow;
use cratarr_discography::discography_catalogue::artist_rows::rows_in;
use cratarr_core::db::file::CatalogueTx;
use cratarr_discography::discography_catalogue::covers::Cover;
use cratarr_discography::discography_catalogue::covers::set_aside_in;
use cratarr_catalogue::catalogue::credits::CreditRow;
use cratarr_discography::discography_catalogue::credits::keep_credits_in;
use rusqlite::Connection;
use cratarr_discography::discography_catalogue::editions::facts_in;
use cratarr_discography::discography_catalogue::editions::hidden_in;
use cratarr_catalogue::catalogue::editions::tracks_in;
use cratarr_domain::facts::List;
use cratarr_discography::discography_catalogue::lists::lists_in;
use cratarr_discography::discography_catalogue::CatalogueRecordRows;
use cratarr_core::now;
use cratarr_discography::discography_catalogue::records::Listing;
use cratarr_discography::discography_catalogue::records::keep_rows_in;
use cratarr_discography::discography_catalogue::records::label_others_in;
use cratarr_discography::discography_catalogue::records::put_reference;
#[cfg(test)]
use rusqlite::params;
#[cfg(test)]
use cratarr_domain::facts::RefTrack;
#[cfg(test)]
use cratarr_domain::ids::served as ids;

/// What records asks of the catalogue.
pub trait RecordsCatalogue {
    /// An artist's rows, by source in the lists' order, then by reference. On a reader. Blocking.
    fn artist_rows(&self, artist: ArtistId) -> Result<Vec<ArtistRow>>;

    /// `artist`'s rows of the album one of `refs` names (a row of their list opened from their page, C56): the row naming it, first by
    /// `refs`' order, and the rows one album with it (`rules::one_list`, A2.3), it first; none where no row names it. On a reader.
    /// Blocking.
    fn artist_rows_naming(&self, artist: ArtistId, refs: &[Ref]) -> Result<Vec<ArtistRow>>;

    /// `cover` set aside as a candidate of `record` (its merges followed): what an Undo puts back, in its caller's transaction
    /// (S11).
    fn set_aside_cover(&self, tx: &CatalogueTx, record: i64, cover: &Cover) -> Result<()>;

    /// What `source` says of `record`'s credits now, read for the reference `of` (`kind:value`): its rows in its order, replacing
    /// what it said for that reference before where they differ; none: asked, and it names none (FA15). `guess`: the reference is a
    /// name-found match the pairing doesn't confirm, so its credits are kept unshown (T-CRED-13). Whether anything changed.
    /// Blocking.
    #[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
    fn keep_credits(&self, tx: &CatalogueTx, record: i64, source: &str, of: &str, rows: Option<&[CreditRow]>, guess: bool, at: i64) -> Result<bool>;

    /// How many artists here have this name's key (`ids::artist_key`): X8, a name two share is never searched by. Blocking.
    fn artists_of_key(&self, key: &str) -> Result<usize>;

    /// Which of these records are editions of one album (F12.1, `groups_of`), each group the edition shown first: one with a copy in
    /// one of `mains` (the main libraries), else the fullest. Records gone (merged, retired) are left out. Nothing is written: they
    /// stay two records (Q8). Of the records the viewer sees (RG6): `off` the catalogue folders of the libraries they have off. On a
    /// reader, never the writer's lock. Blocking.
    fn edition_groups(&self, records: &[i64], mains: &[i64], off: &[i64]) -> Result<Vec<Vec<i64>>>;

    /// A record's kept lists, by reference, each marked a guess's where it is (VR8). On a reader. Blocking.
    fn lists_kept(&self, record: i64) -> Result<Vec<List>>;

    /// A record's scheduled read done at `at` (RV12 (d)): kept as a fact with no value, so the schedule waits its time again.
    fn read_at(&self, tx: &CatalogueTx, record: i64, at: i64) -> Result<()>;

    /// A row of a list with no artist of its own opened (C56, Q33: kept at open; `labels::open_record`): kept as `keep_listing(None, …)`
    /// keeps it, judged with the other rows of its list (RG5, X8 across the whole list): where a label's page opened it, the rows of that
    /// label's kept lists of its names (`label_others_in`); and `listed` more, those Beyond listed beside it (`beyond::listed_others`).
    /// Its record; none for no row. Blocking.
    fn keep_opened(&self, tx: &CatalogueTx, row: &Listing, label: Option<i64>, listed: usize) -> Result<Option<i64>>;

    /// `set_reference`, taking a reference another subject holds alone by its files or a guess: a certain match's release, as
    /// MusicBrainz matched the record's own tracks to it (where one release's files make two records, G1). A link pasted by
    /// hand stays where it is. Blocking.
    fn take_reference(&self, tx: &CatalogueTx, subject: &str, r: &cratarr_catalogue::catalogue::identity::Ref, how: &str) -> Result<bool>;
}

impl RecordsCatalogue for Catalogue {
    fn artist_rows(&self, artist: ArtistId) -> Result<Vec<ArtistRow>> {
        rows_in(&*self.reader()?, artist)
    }

    fn artist_rows_naming(&self, artist: ArtistId, refs: &[Ref]) -> Result<Vec<ArtistRow>> {
        use cratarr_domain::identity::title_key;
        let rows = self.artist_rows(artist)?;
        let names = |row: &ArtistRow, r: &Ref| row.refs().iter().any(|x| x.source == r.source && x.kind == r.kind && x.value.eq_ignore_ascii_case(&r.value));
        let Some(at) = refs.iter().find_map(|r| rows.iter().position(|row| names(row, r))) else { return Ok(Vec::new()) };
        let albums: Vec<rules::Album> = rows.iter().map(|r| rules::Album { refs: r.refs().iter().map(|x| (x.source.clone(), x.kind.clone(), x.value.to_ascii_lowercase())).collect(), key: title_key(&r.title) }).collect();
        let placed = rules::one_list(&[], &albums);
        let lead = |i: usize| match placed[i] {
            rules::Placed::Row(j) => j,
            _ => i,
        };
        let group = lead(at);
        let mut out = vec![rows[at].clone()];
        out.extend((0..rows.len()).filter(|&i| i != at && lead(i) == group).map(|i| rows[i].clone()));
        Ok(out)
    }


    fn set_aside_cover(&self, tx: &CatalogueTx, record: i64, cover: &Cover) -> Result<()> {
        let end = cratarr_discography::records::merged_end(tx, record)?.unwrap_or(record);
        set_aside_in(tx, end, cover)
    }

    fn keep_credits(&self, tx: &CatalogueTx, record: i64, source: &str, of: &str, rows: Option<&[CreditRow]>, guess: bool, at: i64) -> Result<bool> {
        let changed = keep_credits_in(tx, record, source, of, rows, guess, at)?;
        Ok(changed)
    }

    fn artists_of_key(&self, key: &str) -> Result<usize> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        Ok(self.reader()?.prepare_cached("SELECT count(*) FROM artists WHERE key = ?1")?.query_row([key], |r| r.get::<_, i64>(0))? as usize)
    }

    fn edition_groups(&self, records: &[i64], mains: &[i64], off: &[i64]) -> Result<Vec<Vec<i64>>> {
        if records.len() < 2 {
            return Ok(Vec::new());
        }
        let read = |db: &Connection| -> Result<Vec<Vec<i64>>> {
            // RG6 (the libraries switched on): a record whose every copy lies in a library the viewer has off is no edition they see.
            let hidden = hidden_in(db, records, off)?;
            let seen: Vec<i64> = records.iter().copied().filter(|r| !hidden.contains(r)).collect();
            let facts = facts_in(db, &seen, mains)?;
            editions::groups_of(&facts, |r| tracks_in(db, r))
        };
        read(&*self.reader()?)
    }

    fn lists_kept(&self, record: i64) -> Result<Vec<List>> {
        lists_in(&*self.reader()?, record)
    }

    fn read_at(&self, tx: &CatalogueTx, record: i64, at: i64) -> Result<()> {
        self.said(tx, record, "read", "schedule", "", None, at)
    }

    fn keep_opened(&self, tx: &CatalogueTx, row: &Listing, label: Option<i64>, listed: usize) -> Result<Option<i64>> {
        let at = now();
        let others = match label {
            Some(label) => label_others_in(tx, label, row)?,
            None => 0,
        } + listed;
        let kept = keep_rows_in(tx, None, std::slice::from_ref(row), "link", at, Some(at), Some(others))?;
        Ok(kept.into_iter().next())
    }

    fn take_reference(&self, tx: &CatalogueTx, subject: &str, r: &cratarr_catalogue::catalogue::identity::Ref, how: &str) -> Result<bool> {
        let kept = put_reference(tx, subject, r, how, now(), true)?.kept();
        Ok(kept)
    }
}

#[cfg(test)]
mod tests;
