//! Discography's methods on the catalogue, as an extension trait the move made.

mod adding;
pub mod artist_rows;
pub mod artists;
pub(crate) mod bandcamp_credits;
pub mod bandcamp_pages;
pub mod covers;
pub mod credits;
pub mod editions;
pub mod facts;
pub mod holding;
pub(crate) mod issues_known;
pub mod named_by_records;
pub mod labels;
pub mod lists;
mod record_log;
pub mod records;
use cratarr_domain::ids::FolderKey;
use std::collections::HashMap;

use anyhow::Result;
use cratarr_domain::facts::{Present, RefTrack, pairs_with};
use cratarr_rules::holding::Library;
use rusqlite::{OptionalExtension, params};

use cratarr_store::catalogue::Catalogue;
use cratarr_store::catalogue::PRESENT_F;
use cratarr_catalogue::catalogue_ext::served::fact_value;
use cratarr_catalogue::catalogue_ext::adding::RecordNames;
use cratarr_catalogue::catalogue_ext::adding::most;
use cratarr_catalogue::catalogue_ext::adding::record_of;
use cratarr_catalogue::catalogue_ext::{CatalogueChanges, CatalogueFolders, CatalogueTags, CatalogueMoves};
use cratarr_core::db::file::CatalogueTx;
use cratarr_domain::ids::ArtistId;
use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_core::now;
use cratarr_domain::ids::served as ids;
use cratarr_domain::ids::AccountId;
use std::collections::BTreeSet;
use rusqlite::Connection;
use cratarr_index::catalogue::artists::Credits;
use std::collections::HashSet;
use crate::credit_hand;
use cratarr_catalogue::catalogue::credits::Kept;
use std::collections::BTreeMap;
use crate::label_join;
use crate::discography_catalogue::labels::ROW_COLUMNS;
use cratarr_domain::facts::Reference;
use crate::discography_catalogue::lists::APART;
use std::sync::atomic::Ordering;
use anyhow::Context;
use cratarr_rules::holding::EXPECTED_SECS;
use crate::discography_catalogue::records::FORGETTABLE;
use crate::discography_catalogue::records::LIBRARY_ARTISTS;
use crate::discography_catalogue::records::LISTS_FORGETTABLE;
use crate::discography_catalogue::records::UNKEPT;
use cratarr_catalogue::catalogue_ext::records::had;
use cratarr_catalogue::catalogue_ext::records::one_live_artist_in;

/// `read` on a reader, its statements made as the records (SE2: the records' tables read).
fn read_as_records<T>(catalogue: &Catalogue, read: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let db = catalogue.reader()?;
    read(&db)
}

/// What `source` said of `artist`'s relations (REL.2), as kept: every kind, aliases too. Read on `db`, a write's
/// transaction.
fn relations_said_in(db: &rusqlite::Connection, artist: ArtistId, source: &str) -> Result<Vec<cratarr_domain::relations::Kept>> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut st = db.prepare_cached("SELECT kind, ref, name, namesake, past FROM artist_relations WHERE artist = ?1 AND source = ?2 ORDER BY kind, ref")?;
    let rows = st.query_map(params![artist.number(), source], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?;
    let mut out = Vec::new();
    for row in rows {
        let (kind, reference, name, namesake, past) = row?;
        if let Some(kind) = cratarr_domain::relations::Kind::parse(&kind) {
            out.push(cratarr_domain::relations::Kept { kind, reference, name, namesake, past });
        }
    }
    Ok(out)
}

/// The catalogue file's open steps, each its owner's (decision 0115 point 3): the top lists them in order and hands them to
/// `Catalogue::open_as_is_with`.
pub mod open_steps {
    /// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
    #[cfg(any(test, feature = "test-utils"))]
    pub mod testing {
        use std::path::Path;
        use std::sync::Arc;

        use cratarr_store::catalogue::Catalogue;
        use cratarr_store::catalogue::open_steps::OpenStep;
        use cratarr_store::catalogue::open_steps::testing::Others;
        use cratarr_store::catalogue::open_steps::testing::steps;

        /// Tests below the top: every owner's steps in the order the top lists them (its test checks they are the same).
        pub fn for_tests() -> Vec<OpenStep> {
            steps(Others {
                library_log: Some(cratarr_catalogue::index_log::OPEN),
                records_log: Some(crate::record_log::OPEN),
                file_marks: Some(cratarr_catalogue::changed_files::OPEN),
            })
        }

        /// Tests: the catalogue in `file` (in memory without one) as the top opens it, its folders as kept: what a server is opened
        /// over, or an app or a library made on.
        pub fn open_as_top(file: Option<&Path>) -> Arc<Catalogue> {
            Arc::new(Catalogue::open_as_is_with(file, &for_tests()).expect("a catalogue"))
        }
    }

}

/// Who an artist is: their id, name, number, state, namesakes, aliases and relations.
pub trait CatalogueArtists {
    /// The artist a name is, given an id if it has none: what a build's credit by a name with no id is (C55's first of the name).
    /// Never for a name from outside (a heart, an import, a play: ENT.3, T-DC3-2), which is a bare name (`artist_of`). Blocking.
    fn artist_for(&self, tx: &CatalogueTx, name: &str) -> Result<i64>;

    /// An artist of their own, though another has the name (C55): a new id, and the next number of the name. A split, and
    /// Beyond's artists (C57, `artist_by_reference`), which no name merges. Blocking.
    fn artist_apart(&self, tx: &CatalogueTx, name: &str) -> Result<i64>;

    /// A source's answer for an artist's id kept (NAMES.14): its name, or none ("asked, none"), at `at`. The same name read again,
    /// or none again, keeps its time (it has answered it since then: OQ-NAMES-3 (a)); a name after none, or another name, is said from `at`. The
    /// artists' names worked out again with it. Whether the name shown changed. Blocking.
    fn keep_artist_said(&self, tx: &CatalogueTx, artist: ArtistId, source: &str, name: Option<&str>, at: i64) -> Result<bool>;

    /// When a source last answered for an artist's id (its `read_at`), where it was ever asked: what an open's read is paced by
    /// (NAMES.14). Blocking.
    fn artist_said_at(&self, artist: ArtistId, source: &str) -> Result<Option<i64>>;

    /// The name set by hand on an artist (NAMES.6): `name` (none: Reset, the hand's let go), by `who` in Change `change`; the names
    /// worked out again. The hand's name it had before, and whether one was set. Blocking.
    fn set_hand_name(&self, tx: &CatalogueTx, artist: ArtistId, name: Option<&str>, who: Option<&AccountId>, change: Option<i64>, at: i64) -> Result<Option<String>>;

    /// The hand's name on an artist, and the Change that set it, where one is set. Blocking.
    fn hand_name(&self, artist: ArtistId) -> Result<Option<(String, Option<i64>)>>;

    /// What names an artist (NAMES.1's inputs, for its view), and the names other artists hold by their own id that are one of its
    /// own. On a reader. Blocking.
    fn name_said(&self, artist: ArtistId) -> Result<(artists::NameSaid, Vec<String>)>;

    /// An artist's state (ENT.4, 0104's machines): known (with the one it was joined into, where it was), forgotten since a time
    /// (its tombstone), or never made. On a reader. Blocking.
    fn artist_state(&self, artist: ArtistId) -> Result<artists::ArtistState>;

    /// The artist a source's id names (C57: an artist of Beyond's opened, OQ12 (a)): the one who holds it; else, where the id is the
    /// source's first sure match for the name (`sure`, U6), the one live artist of the name who holds no id at that source (Z2), as
    /// the monthly read finds a library artist by their name (`discover::mb_artist_by_name`); else one of their own made now, as
    /// `artist_apart` makes them (the name's next number where another has it). Two or more of the name, one holding another id,
    /// or an id not the name's sure match (a namesake opened on purpose) say nothing of which: a new artist. The one found or made
    /// holds the id, found `how`. In one transaction, so two opens at once make one artist. Blocking.
    fn artist_by_reference(&self, tx: &CatalogueTx, r: &cratarr_catalogue::catalogue::identity::Ref, name: &str, how: &str, sure: bool) -> Result<i64>;

    /// Each of these artists' number for their name (C55, G5), where they have one, in one query: what a list shows as "Name (n)"
    /// where it holds two of a name. On a reader. Blocking.
    fn artist_numbers(&self, artists: &[ArtistId]) -> Result<HashMap<i64, i64>>;

    /// An artist as their page names them (C55): their name, number, and whether another artist has the name. None: no such
    /// artist, or one forgotten. On a reader. Blocking.
    fn artist_named(&self, artist: ArtistId) -> Result<Option<artists::Named>>;

    /// These artists and every live artist of their names (their key), each with its shown name and the artist references it holds:
    /// what identity judges a Listed artist against before an Out matches it by id (MATCH.5, X8; NAMES.17). On a reader. Blocking.
    fn here_with_namesakes(&self, artists: &[ArtistId]) -> Result<Vec<cratarr_domain::identity::Here>>;

    /// An artist's aliases (MATCH.2, REL.7; `artist_relations` of kind `alias`, whatever their source), as their sources write them,
    /// once each. On a reader. Blocking.
    fn aliases_of(&self, artist: ArtistId) -> Result<Vec<String>>;

    /// `source`'s whole answer of `artist`'s relations kept (REL.2): what it no longer gives goes, what it gives newly comes, what
    /// changed is changed (`relations::diff`), in one transaction; the same answer writes nothing, so its view is told nothing. A
    /// change of its aliases reaches search and the bare name's lookup at once. What changed. Blocking.
    fn keep_relations(&self, tx: &CatalogueTx, artist: ArtistId, source: &str, found: &[cratarr_domain::relations::Found], at: i64) -> Result<cratarr_domain::relations::Diff>;

    /// Every relation kept of `artist`, of every source (REL.2), and the artists here a view may resolve them to (`relations::shown`'s
    /// `here`): each live artist holding a reference one names, or whose key is one's name's, with the references it holds. On a
    /// reader. Blocking.
    fn relations_of(&self, artist: ArtistId) -> Result<(Vec<cratarr_domain::relations::Row>, Vec<cratarr_domain::identity::Here>)>;

    /// Every live artist's aliases (`aliases_of`), by id: what search and the device's index find an artist by besides its one name
    /// (MATCH.2). On a reader. Blocking.
    fn aliases_by_artist(&self) -> Result<HashMap<i64, Vec<String>>>;

    /// Every live artist (not joined into another), by id with its shown name: what an Out entry by a name resolves against once an
    /// artist of the name exists (T-NAMES-8). On a reader. Blocking.
    fn artists_shown(&self) -> Result<Vec<(String, String)>>;

    /// Tests elsewhere: every artist's name worked out again (`names_again`), as a record pass ends.
    #[cfg(any(test, feature = "test-utils"))]
    fn names_again_for_tests(&self) -> Vec<i64>;

    /// The artist a name is, if it has an id (T-DC3-6): the one whose shown name it is (among namesakes C55's first), else the one
    /// artist holding it as an alias, else none. It gives none: a look at a name must not make an artist of it. Blocking.
    fn artist_of(&self, name: &str) -> Result<Option<i64>>;

    /// Every artist's id by their key (`ids::artist_key`). Blocking.
    fn artist_ids(&self) -> Result<HashMap<String, i64>>;

    /// Every artist's id by their key, these names' among them: those new here are given theirs together, as a first build
    /// meets thousands. In the names' order, so a library read twice numbers its artists alike. Blocking.
    /// What the served library reads to serve artists by id (NAMES.25, MATCH.4's track rule): each record's credited artists in
    /// credit order, each with its name's key; and each MusicBrainz artist id's holder (lower case). On a reader. Blocking.
    fn served_credits(&self) -> Result<Credits>;

    fn artists_for(&self, tx: &CatalogueTx, names: &BTreeSet<String>) -> Result<HashMap<String, i64>>;

    /// `note_artists_moved`, in a transaction of its own. Blocking.
    #[cfg(any(test, feature = "test-utils"))]
    fn note_artists_moved(&self, tx: &CatalogueTx) -> Result<usize>;

    /// The live artists of a name's key (identity's), in id order: a hand's part resolves only where exactly one is (MATCH.11, X8).
    /// Blocking.
    fn artists_of_name(&self, name: &str) -> Result<Vec<i64>>;

    /// The one live artist holding `name` as an alias (T-DC3-6); none where none or several do. Blocking.
    fn alias_holder(&self, name: &str) -> Result<Option<i64>>;

    /// The artists whose MusicBrainz id is only a list's (`artist_list_ids`: the id a list was fetched by, often a name search's),
    /// none of their references holding one: (artist, that id), by artist. What their files say is the library's to hand beside it
    /// (the owner, 2026-12-08: where the two disagree, a hand settles it; neither is chosen silently). Blocking.
    fn artists_listed_unsettled(&self) -> Result<Vec<(i64, String)>>;

    /// An artist as their page reads them (C53a): their name, and what each source knows them by, with when their list there was
    /// read last (`read_at`). None: no such artist. On a reader. Blocking.
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn artist_known(&self, artist: ArtistId) -> Result<Option<(String, Vec<(cratarr_catalogue::catalogue::identity::Ref, records::ReferenceRow)>)>>;

    /// A related artist as the library has them (A1.2; MATCH.5, MATCH.6's A9): identity's one judgement of a Listed artist against the
    /// artists here (`judge_artist`: the holder of their MusicBrainz id, else the one artist of their name holding none, X8), marked
    /// only where the library has albums by them. On a reader. Blocking.
    fn library_artist_of(&self, mbid: Option<&str>, name: &str) -> Result<Option<i64>>;

    /// The artists here linked by the records the house has (ART-5, `named_by_records`), one or (`only` none) all: how many ids were
    /// given, the served library owed a refresh where any was. Read on a reader, written only where there is one to give; nothing is
    /// asked outside. Blocking.
    fn link_by_records(&self, only: Option<ArtistId>) -> Result<usize>;
}

/// Artists made one or kept apart, and the Undo of it.
pub trait CatalogueArtistJoins {
    /// The pairs `id_twins` joins, as the catalogue holds them now: the artists known (not joined, not forgotten), whether each holds
    /// a MusicBrainz id, and every record's credited artists. Blocking.
    fn id_twins_now(&self) -> Result<Vec<(i64, i64)>>;

    /// `from` joined into `into` by hand (MATCH.8; ENT.4: `from` answers as merged into `into`), in one IMMEDIATE transaction: every
    /// credit of `from` is `into`'s (a record crediting both keeps `into`'s; the records' printed extras let go for the next pass,
    /// the extras rule), every reference and relation it holds is `into`'s, its name `into`'s alias, by the hand; C55's numbers are
    /// untouched; the names worked out again. None, nothing done: either is no longer known (ENT.11 (c): never half of a join and a
    /// forget), one is already joined into another, or they are one. What it moved, for its Undo. Blocking.
    fn join_artists(&self, tx: &CatalogueTx, from: i64, into: i64, at: i64) -> Result<Option<artists::Joined>>;

    /// A join's Undo (MATCH.8 (c), (g)): `from` known again with what the join moved back where it was, in one IMMEDIATE transaction;
    /// a record credited since by an id `from` holds again follows it back (its holder again, T-DC3-35). False, nothing done: `from`
    /// is no longer joined into `into` (a change on top, CP5). Blocking.
    fn unjoin_artists(&self, tx: &CatalogueTx, joined: &artists::Joined) -> Result<bool>;

    /// What a join's Change `change` moved, kept for its Undo (`data`, the command's own JSON). Blocking.
    fn keep_join(&self, tx: &CatalogueTx, change: i64, data: &str) -> Result<()>;

    /// Artists kept apart by hand (Keep apart): every pair of `artists` written, smaller first, by the Change `change`; a pair kept
    /// already keeps its own Change. How many pairs were new. Blocking.
    fn keep_apart(&self, tx: &CatalogueTx, artists: &[ArtistId], change: i64, at: i64) -> Result<usize>;

    /// Every pair of artists kept apart by hand, smaller first, in order. On a reader. Blocking.
    fn kept_apart(&self) -> Result<Vec<(i64, i64)>>;

    /// Whether the Change `change` still keeps a pair apart (its Undo not run). Blocking.
    fn apart_kept_by(&self, change: i64) -> Result<bool>;

    /// A hand credit's new artist kept apart from every live artist whose name folds alike (the owner, 2026-12-08: a hand credit to
    /// a new artist is a hand's word that they are two), by the hand's own Change, undone with it (`unkeep_apart`). How many pairs
    /// were new. Blocking.
    fn keep_made_apart(&self, tx: &CatalogueTx, made: i64, change: i64, at: i64) -> Result<usize>;

    /// A Keep apart undone: the pairs its Change wrote let go. How many. Blocking.
    fn unkeep_apart(&self, tx: &CatalogueTx, change: i64) -> Result<usize>;

    /// What a join's Change moved, where it is still kept (not undone). Blocking.
    fn join_kept(&self, change: i64) -> Result<Option<String>>;

    /// A join undone: what it moved let go. Blocking.
    fn forget_join(&self, tx: &CatalogueTx, change: i64) -> Result<()>;

    /// Where each joined artist went (ENT.4, MATCH.8): each merged id to the live artist it answers as, following a chain of joins.
    /// On a reader. Blocking.
    fn merged_artists(&self) -> Result<HashMap<i64, i64>>;
}

/// A source's list of an artist's records: its rows, what of it is not had, when it is read again.
pub trait CatalogueArtistLists {
    /// `source`'s list of `artist` read now and kept as their rows (`keep_rows_in`, ENT.14 (e)), and when it was read: no record, no
    /// credit, no reference. `whole`: as `keep_rows_in` takes it. How many rows. Blocking.
    fn keep_artist_rows(&self, tx: &CatalogueTx, artist: ArtistId, source: &str, list: &[records::Listing], whole: bool) -> Result<usize>;

    /// The id `artist`'s list was found by now (`how`: a search, MusicBrainz's link), kept with their rows (ENT.14: not a reference),
    /// where no other artist holds it, as a reference or as the id a list of theirs was found by (A2.1.3, A2.2.2): else that artist,
    /// and nothing kept. Blocking.
    fn list_found(&self, tx: &CatalogueTx, artist: ArtistId, known: &Ref, how: &str) -> Result<Option<i64>>;

    /// A record opened from a row of `artist`'s list credited to them (`listing`), where nobody is credited on it yet (Z3). Whether it
    /// was. Blocking.
    fn credit_listed(&self, tx: &CatalogueTx, record: i64, artist: ArtistId) -> Result<bool>;

    /// An artist's records not had, as their page lists them (C53a): every record credited to them, of the kinds albums and EPs
    /// or of none yet (a list that gives no type, Q32), that no record holds the files of (the one had rule, `holders_in`: by
    /// references first, then by names where nothing contradicts); a retired one as not had, with when it went (OQ16), unless a
    /// live record holds its release group; each album once (`once_each`). On one reader, never the writer's lock. Blocking.
    fn missing_of(&self, artist: ArtistId) -> Result<Vec<records::Requested>>;

    /// Every record not had of the artists the library has albums by (C53b, Discover's missing list), but those with no list of
    /// their own (Z1: "Various Artists", MusicBrainz's "[unknown]"), each under the album artist it credits first, as their pages
    /// list them (`missing_of`'s rule: by the one had rule, a retired record per OQ16, each album once); and how many of those
    /// artists have a list read anywhere; with each artist's list rows no record holds (ENT.14 (e)). On one reader, never the writer's
    /// lock. Blocking.
    fn missing_everywhere(&self) -> Result<(Vec<(i64, crate::discography_catalogue::artist_rows::NotHad)>, usize)>;

    /// Records a list names, kept (C47): each found by its references first, else by `identity::same_listing` among the
    /// records of its name, else, of an artist's own list, the record of theirs of its names (F2, `keep_listing_in`), else a record
    /// not had of its own, credited to `artist` where the list is one artist's, as is one found that no artist is credited on (Z3).
    /// Its references are kept, found `how`. Their ids, in the list's order. Blocking.
    fn keep_listing(&self, tx: &CatalogueTx, artist: Option<ArtistId>, list: &[records::Listing], how: &str) -> Result<Vec<i64>>;

    /// A1.1: an artist's Discogs list as the records of their own it names, in its order. A row whose references find a record that
    /// holds more than Discogs' (MusicBrainz's record of that master, a had one) is kept as found, whatever its type (A1.1.3). Else a
    /// release row typed an album or an EP of theirs by its format (`discogs_listing`); a master row by its type as kept
    /// (`discogs_master_types`), else set aside untyped (`artist_master_rows`) for the typing pass. A row it leaves out whose record holds
    /// Discogs' references alone (one an earlier read made) lets go of this artist's list credit, so it leaves their page; never a had,
    /// hand-linked or merged one, nor one the user data names (`protected`: a request keeps a record); none of them where all that keeps a
    /// record is not known (`protected` none). Blocking.
    fn discogs_own(&self, tx: &CatalogueTx, artist: ArtistId, rows: Vec<records::Listing>, at: i64, protected: Option<&std::collections::BTreeSet<i64>>) -> Result<Vec<records::Listing>>;

    /// The Discogs masters waiting for a type (A1.1.2): named by an artist's list, untyped, not tried since `since`; at most `most`, the
    /// newest named first. Blocking.
    fn masters_to_type(&self, since: i64, most: usize) -> Result<Vec<u64>>;

    /// Whether `master` still waits for its type (A1.1.6): untyped, not tried since `since`. Blocking.
    fn master_untyped(&self, master: u64, since: i64) -> Result<bool>;

    /// A master typed by its main release (A1.1.2): `Some(kind)` kept by master (`Some(None)`: no record of the artist's own), and each
    /// artist's row of it that is theirs kept as a row of their Discogs list (ENT.14 (e): no record, no credit); `None`, its main release
    /// unread: tried now, asked again later. Blocking.
    fn master_typed(&self, tx: &CatalogueTx, master: u64, said: Option<Option<String>>, at: i64) -> Result<()>;

    /// An artist's records only Bandcamp knows, or no source, seen at `at` (RT01), never earlier than they were: where a list of
    /// theirs other than Bandcamp's is read (`discover::read_one`), as Bandcamp's own lists only its search box's first answers
    /// (O4); and where the paced re-read finds that neither MusicBrainz nor Discogs knows a library artist (Z4), as it never reads
    /// Bandcamp's. Blocking.
    fn bandcamp_only_seen(&self, tx: &CatalogueTx, artist: ArtistId, at: i64) -> Result<()>;

    /// The library artists the paced re-read comes to at `now` (RT01c): of the artists with albums here but those with no list of
    /// their own (`library_artists_in`, Z1), a thirtieth (rounded up), those whose MusicBrainz or Discogs list was read, or come to,
    /// longest ago first, never first of all; each with its sources (`REREAD_SOURCES`) a month old or never read. On a reader.
    /// Blocking.
    fn rereads_due(&self, now: i64) -> Result<Vec<(i64, Vec<&'static str>)>>;

    /// The paced re-read came to an artist's list at `source` at `at` (RT01c), read or not: it comes again a month later. Never
    /// earlier than it came before. Blocking.
    fn reread_tried(&self, tx: &CatalogueTx, artist: ArtistId, source: &str, at: i64) -> Result<()>;

    /// An artist's records not had seen at `at` (RT01c), never earlier than they were, and their list rows dated so (ENT.14 (e)):
    /// where the paced re-read could not read their list (it failed, or its source is switched off, or the background paused), so an
    /// outage, a switch or a pause never makes an album forgotten. Blocking.
    fn artist_records_seen(&self, tx: &CatalogueTx, artist: ArtistId, at: i64) -> Result<()>;
}

/// Who a record credits, as its files and the services say.
pub trait CatalogueCredits {
    /// An artist's records here (ENT.13), as a viewer with the catalogue folders `off` switched off sees them (0.18.12, the chips'
    /// (a)): those crediting it that hold a live track with a copy in a folder switched on, or with no copy (on while any copy is,
    /// LC9: none has no library to switch off) — its own; and those its lists name, not had: the records credited by a list
    /// (`listing`) and its list rows (ENT.14 (e)). One count for the artist's own page and each related artist's `had`. On a reader.
    /// Blocking.
    fn artist_records(&self, artist: ArtistId, off: &[i64]) -> Result<(usize, usize)>;

    /// The live records crediting an artist (what names it on its line). Blocking.
    fn records_crediting(&self, artist: ArtistId) -> Result<Vec<i64>>;

    /// SCENARIOS-JA's backings, read once for a pass over files (`FolderRules::with_backed`). On a reader. Blocking.
    fn join_backing(&self) -> Result<(std::collections::BTreeSet<String>, std::collections::BTreeSet<String>)>;

    /// Every credit a record keeps (the services'), every source's, in order. On a reader. Blocking.
    fn credits_kept(&self, record: i64) -> Result<Vec<Kept>>;

    /// What a record's credits are worked out from (`credits_read_in`), on one reader in one read transaction: the record it is now
    /// (a merged one's end, RV3). The view's read beside `record_read` (its rev read before both, LV2). Blocking.
    fn credits_read(&self, record: i64, library: &dyn Fn(i64) -> cratarr_rules::holding::Library) -> Result<cratarr_domain::credits::Credits>;

    /// Whether a stored credit (no guess's) names this source's id. On a reader. Blocking.
    fn credited(&self, source: &str, person: &str) -> Result<bool>;

    /// A record's credited artists with their names, in credit order, on a reader (a record's page never waits on the writer). M8,
    /// M9. Blocking.
    fn record_credits_named(&self, record: i64) -> Result<Vec<(i64, String)>>;

    /// A record's artists, in order. Blocking.
    fn record_artists(&self, record: i64) -> Result<Vec<i64>>;

    /// F18.1: a record opened from a list's row (a label's, Beyond's) credited at once where nobody is yet: by the artist reference
    /// its row names (MusicBrainz's credit), to the artist holding it, else one found or made by it (`artists::by_reference_in`, `link`,
    /// the one live artist of the name holding none of that source's ids where there is exactly one); else, where its name may decide
    /// (`by_name`: not a name Discogs marks as shared), the one live artist of the name where exactly one has it (X8); else nobody yet
    /// (Z3), until its release is read or its artist's own list names it. The artist credited. Blocking.
    fn credit_opened(&self, tx: &CatalogueTx, record: i64, artist: Option<&cratarr_catalogue::catalogue::identity::Ref>, name: &str, by_name: bool) -> Result<Option<i64>>;
}

/// A record's credit set by hand: the hand's, its picker, its Undo.
pub trait CatalogueHandCredits {
    /// A record's main artists as stored now, in order (MATCH.11, MATCH.12's plan). Blocking.
    fn record_mains(&self, record: i64) -> Result<Vec<crate::credit_hand::MainNow>>;

    /// A record's hand credit; none: its files speak. Blocking.
    fn hand_credit(&self, record: i64) -> Result<Option<crate::credit_hand::HandCredit>>;

    /// A record's mains set by hand to `mains` by the Change `change` (MATCH.11, MATCH.12), or put back to an earlier hand credit (an
    /// Undo). Blocking.
    fn set_hand_credit(&self, tx: &CatalogueTx, record: i64, mains: &[crate::credit_hand::HandMain], change: Option<i64>, at: i64) -> Result<()>;

    /// A record's hand credit let go (Reset, MATCH.11 (d)): its credit its files' again, for that record alone. Whether it held one.
    /// Blocking.
    fn reset_hand_credit(&self, tx: &CatalogueTx, record: i64, at: i64) -> Result<bool>;

    /// The records offered to follow a hand's split or change of `artist` on `record` (MATCH.11's "offer the rest", MATCH.12's offer):
    /// every other live record whose files credit `artist` by the same spelling with no id, as stored. Never one credited by an id, by
    /// the hand, or by a list; never a search. Blocking.
    fn offer_of(&self, artist: ArtistId, record: i64) -> Result<Vec<i64>>;

    /// A new artist of `name` made by the hand (MATCH.11's "Commodo", MATCH.12's name no artist has): Listed, no reference, asked of
    /// no source here. Blocking.
    fn artist_by_hand(&self, tx: &CatalogueTx, name: &str, at: i64) -> Result<i64>;

    /// An artist a hand's Change made, forgotten at its Undo where it holds nothing else (MATCH.11 (d)): no record, no reference, no
    /// relation, no kept credit, nothing `kept` names (a heart, an Out, a seed: the user data and the stores). What its own lookups
    /// stored goes with it. Whether it was forgotten. Blocking.
    fn forget_made_artist(&self, tx: &CatalogueTx, artist: ArtistId, kept: &BTreeSet<i64>, now: i64) -> Result<bool>;

    /// What a hand credit's Change `change` moved, kept for its Undo (`data`, the command's own JSON). Blocking.
    fn keep_hand_change(&self, tx: &CatalogueTx, change: i64, data: &str) -> Result<()>;

    /// What a hand credit's Change moved, while its Undo may come. Blocking.
    fn hand_change_kept(&self, change: i64) -> Result<Option<String>>;

    /// A hand credit's Change undone: what it moved let go. Blocking.
    fn forget_hand_change(&self, tx: &CatalogueTx, change: i64) -> Result<()>;

    /// A pick's context (MATCH.11's namesakes, PAGE9-REPORT's "What waits"): the live records crediting `artist`, each its number and
    /// title (by title), and the ids it holds, each its source and value, so a namesake is picked by what it is, never its name alone.
    /// From what is stored. Blocking.
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn pick_context(&self, artist: ArtistId) -> Result<(Vec<(i64, String)>, Vec<(String, String)>)>;

    /// The picker's suggestions for changing a record's artist `artist` (MATCH.12, the owner 15:25), from what is stored, asking no
    /// source (`credit_hand::picker_of`). At most `most`. Blocking.
    fn picker_of(&self, artist: ArtistId, q: &str, most: usize) -> Result<Vec<(i64, String, &'static str)>>;
}

/// What is owed to the change log: artists, labels, records.
pub trait CatalogueOwed {
    /// The artists owed to the change log (LVA.1), oldest first, at most `most`, each: (n, artist, whether it is still known). On a
    /// reader. Blocking.
    fn owed_artists(&self, most: usize) -> Result<Vec<(i64, i64, bool)>>;

    /// These artists owed to the change log (LVA.1) by a write no trigger here sees: what their view shows changed in the artist
    /// store, another file (their picture or description: PIC.5). Blocking.
    fn owe_artists(&self, tx: &CatalogueTx, artists: &[ArtistId]) -> Result<()>;

    /// Of `artists`, those owed to the change log, as `owed_artists` reads them: (n, artist, whether it is still known). On the
    /// writer, so it reads what was just owed. Blocking.
    fn owed_artists_of(&self, artists: &[ArtistId]) -> Result<Vec<(i64, i64, bool)>>;

    /// These owed artists are in the change log: each goes, unless owed again since. Blocking.
    fn owed_artists_moved(&self, tx: &CatalogueTx, moved: &[(i64, i64, bool)]) -> Result<()>;

    /// Labels a view shows that changed (LVA.1), owed to the change log: (its row, the label, whether it is still known), the oldest
    /// first, at most `most`. On the writer (CP9). Blocking.
    fn owed_labels(&self, most: usize) -> Result<Vec<(i64, i64, bool)>>;

    /// These labels owed to the change log now (SCENARIOS-DC3 LVA.4, F8), as `owe_artists` owes artists: a label's list read ended,
    /// whatever it found or failed, which its view shows (`looking` ends, with its rows or why there are none) though a failed read
    /// writes nothing the triggers watch. Each row the latest, as a trigger owes it. Blocking.
    fn owe_labels(&self, tx: &CatalogueTx, labels: &[i64]) -> Result<()>;

    /// Of `labels`, those owed to the change log, as `owed_labels` reads them: (n, label, whether it is still known). On the writer.
    /// Blocking.
    fn owed_labels_of(&self, labels: &[i64]) -> Result<Vec<(i64, i64, bool)>>;

    /// These owed labels are in the change log: each goes, unless owed again since. Blocking.
    fn owed_labels_moved(&self, tx: &CatalogueTx, moved: &[(i64, i64, bool)]) -> Result<()>;

    /// These records owed to the change log (LV11's way: moved once the served library has them): what a build that serves their
    /// artists under other ids says, though no catalogue row changed (NAMES.25: a synced device learns of each once, no reset).
    /// Blocking.
    fn owe_records(&self, tx: &CatalogueTx, records: &[i64]) -> Result<()>;

    /// The records owed to the change log, oldest first, at most `most`, each as it is now. On a reader. Blocking.
    fn owed_records(&self, most: usize) -> Result<Vec<crate::record_log::Owed>>;

    /// Of `records`, those owed to the change log, each as it is now: what a command's Change wrote, logged before its answer
    /// (CP9). On the writer, so it reads what the Change just committed. Blocking.
    fn owed_records_of(&self, records: &[i64]) -> Result<Vec<crate::record_log::Owed>>;

    /// These owed rows are in the change log: each goes, unless it was owed again since it was read. Blocking.
    fn owed_moved(&self, tx: &CatalogueTx, moved: &[crate::record_log::Owed]) -> Result<()>;
}

/// A record's kept cover.
pub trait CatalogueCovers {
    /// A record's cover as kept (its merges followed), chosen or a service's first. Blocking.
    fn kept_cover(&self, record: i64) -> Result<Option<covers::Cover>>;

    /// Keeps `cover` as `record`'s (its merges followed), the one before answered (what an Undo puts back), in its caller's
    /// transaction (S11). Its record owes the change log its picture (LV1).
    fn keep_cover(&self, tx: &CatalogueTx, record: i64, cover: &covers::Cover) -> Result<Option<covers::Cover>>;

    /// `record`'s kept cover let go of (Reset; an Undo with nothing before), the one it was answered, in its caller's
    /// transaction (S11).
    fn drop_cover(&self, tx: &CatalogueTx, record: i64) -> Result<Option<covers::Cover>>;

    /// T-COU-21: the picks a 0.17 file run became, dropped by that run's Undo: the records whose picture it was. Blocking.
    fn drop_covers_of_run(&self, tx: &CatalogueTx, run: i64) -> Result<Vec<i64>>;

    /// The candidate of `record` from `source` at `at`, if still kept. Blocking.
    fn candidate_cover(&self, record: i64, source: &str, at: i64) -> Result<Option<covers::Cover>>;

    /// The candidates a record keeps (a merge's other pick, T-COU-20): source and when, the latest first. Blocking.
    fn cover_candidates(&self, record: i64) -> Result<Vec<(String, i64)>>;
}

/// What a Bandcamp page was read as.
pub trait CatalogueBandcampPages {
    /// `page`'s lookup kept as `outcome`, asked by `credit`, at `at`: what it kept before replaced. A page that is no album's keeps
    /// nothing. Blocking.
    fn keep_bandcamp_credit(&self, tx: &CatalogueTx, page: &str, credit: &str, outcome: &str, at: i64) -> Result<()>;

    /// `page`'s lookup as kept, by its normal form; none where none is. On a reader. Blocking.
    fn bandcamp_credit(&self, page: &str) -> Result<Option<bandcamp_credits::KeptCredit>>;

    /// The lookups whose outcome holds `text` (an artist's MusicBrainz id, BCA.7), each by its page: its asker reads which name
    /// them. On a reader. Blocking.
    fn bandcamp_credits_holding(&self, text: &str) -> Result<Vec<(String, bandcamp_credits::KeptCredit)>>;

    /// How many of `page`'s tracks can be heard, as its read just said, at `at`. A page that is no album's keeps nothing. Blocking.
    fn keep_bandcamp_page(&self, tx: &CatalogueTx, page: &str, streamable: usize, at: i64) -> Result<()>;

    /// Of `pages`, those whose last read let none of their tracks be heard, as given. On a reader. Blocking.
    fn silent_bandcamp_pages<'a>(&self, pages: impl IntoIterator<Item = &'a str>) -> Result<HashSet<String>>;
}

/// Labels: who they are, their records, what sources list.
pub trait CatalogueLabels {
    /// Every record's labels by id (LBL.7): what the crates' facts and the device's index say each record is tied to. On a reader.
    /// Blocking.
    fn labels_by_record(&self) -> Result<HashMap<i64, Vec<i64>>>;

    /// The records tied to any of these labels, by any of their labels (LBL.7: what an Out of them leaves out where a pick reads a
    /// record, not a file's facts). Blocking.
    fn records_of_labels(&self, labels: &[i64]) -> Result<Vec<i64>>;

    /// The live labels of a name's bare key (UPG.10: what a label word resolves to), in their ids' order. Blocking.
    fn labels_of_key(&self, name: &str) -> Result<Vec<i64>>;

    /// The label a name is, given an id if it has none. Blocking.
    fn label_for(&self, tx: &CatalogueTx, name: &str) -> Result<i64>;

    /// The live labels whose bare key is the word's (UPG.10's lookup), by id: what `label::word_held` decides on. Blocking.
    fn labels_of_word(&self, word: &str) -> Result<Vec<i64>>;

    /// A label by its id for life. Blocking.
    fn label(&self, id: i64) -> Result<Option<labels::LabelRow>>;

    /// A label's records, each with its catalogue number there ('' none), in the records' order. Blocking.
    fn label_records(&self, label: i64) -> Result<Vec<(i64, String)>>;

    /// A record's labels (C54: its page), each with its catalogue number there ('' none), in the order they were given ids. On a
    /// reader. Blocking.
    fn record_labels(&self, record: i64) -> Result<Vec<(labels::LabelRow, String)>>;

    /// A label as its page reads it (C56, `LabelKept`), on one reader, never the writer's lock: its records, its sources' kept
    /// rows with the record each names now, where its lists stand and what the sources know it by. None: no such label.
    /// Blocking.
    fn label_kept(&self, label: i64) -> Result<Option<labels::LabelKept>>;

    /// The labels About shows, as known (F9), in their order, on one reader: one with a reference, the label that holds it, by it
    /// alone (a label of its name is not it); one with none, the one label of its name where exactly one has it (X8: a name two
    /// share, or none has, is neither; no name, none). Blocking.
    fn labels_shown(&self, asked: &[(Option<Ref>, String)]) -> Result<Vec<Option<i64>>>;

    /// The label a label's reference names (F9: one About shows, opened): the one that holds it; else the one label of its name that
    /// holds none of that source's (`joined_by_name_in`, PB3: one real label, one page), given it; else one made now with it, named
    /// `name`. In one transaction, so two opens at once make or join one. Blocking.
    fn open_label(&self, tx: &CatalogueTx, r: &Ref, name: &str, by_name: bool) -> Result<i64>;

    /// A label's rows read at a source (C56), kept at `at`, each by its reference (found again, as read now); and how far its list
    /// there stands: read from its start where `first` (its time then), and where the next read starts (none: its end, or the
    /// source does not know the label). Blocking.
    #[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
    fn keep_label_rows(&self, tx: &CatalogueTx, label: i64, source: &str, rows: &[labels::LabelListed], next: Option<i64>, first: bool, at: i64) -> Result<()>;

    /// The kept row a reference names (C56: what a row opened says of its record), preferring `label`'s, then the latest read; and
    /// the label it was kept for. Blocking.
    fn label_row_of(&self, r: &Ref, label: Option<i64>) -> Result<Option<(i64, labels::LabelListed)>>;

    /// A record tied to a label it was opened from (C56), with its catalogue number there, where nothing ties it to that label yet:
    /// a label's list's tie (`listing`), which no build touches. Blocking.
    fn tie_label(&self, tx: &CatalogueTx, record: i64, label: i64, catno: &str) -> Result<()>;

    /// A label as a view names it (LBL.5): its name, its number among the labels of its bare key, and whether another label here
    /// has that key (a namesake). None: no such label, or one forgotten. On a reader. Blocking.
    fn label_named(&self, id: i64) -> Result<Option<labels::NamedLabel>>;

    /// Whether another label here has `label`'s bare name (X8, T-LK-10: then no source is searched by it). Blocking.
    fn label_shares_its_name(&self, label: i64) -> Result<bool>;

    /// Every label as search counts it (LBL.3, `LabelInSet`), `off` the catalogue folders the viewer has switched off. On a reader.
    /// Blocking.
    fn labels_in_set(&self, off: &[i64]) -> Result<Vec<labels::LabelInSet>>;

    /// What a source says a label is at another source where it differs from the one the label holds (A17.3): kept, never chosen.
    /// Blocking.
    fn keep_label_said(&self, tx: &CatalogueTx, label: i64, r: &Ref, by: &AccountId) -> Result<()>;

    /// What sources say a label is elsewhere, apart from what it holds (A17.3): each reference with the source whose answer names it.
    /// Blocking.
    fn label_said(&self, label: i64) -> Result<Vec<(Ref, String)>>;

    /// The labels an answer a record's open's job read names (RLB.1-.3, T-DC3-27), tied to that record where it is not had, as the
    /// domain's `tie` decides from what is read here: the label holding the reference; the one label of its bare name holding none of
    /// that source's (`labels_of_name_in`, PB3), where Discogs marks it no namesake's; else one made now with it (numbered, LBL.5);
    /// "Not On Label" none. Each tie with its catalogue number there, its `how` the source whose answer named it (both, comma-joined,
    /// where two answers name one tie). A had record's labels are its files' (the record pass's): none tied here. In one transaction.
    /// The labels tied. Blocking.
    fn tie_read_labels(&self, tx: &CatalogueTx, record: i64, source: &str, labels: &[labels::ReadLabel]) -> Result<Vec<i64>>;
}

/// Labels made one, and the Undo of it.
pub trait CatalogueLabelJoins {
    /// Where each joined label went (MATCH.8 (e), LVA.3): each merged id to the live label it answers as. Blocking.
    fn merged_labels(&self) -> Result<HashMap<i64, i64>>;

    /// `from` joined into `into` by hand (MATCH.8 (e)), in one IMMEDIATE transaction (`label_join::join`). None, nothing done: either
    /// is not a live label, or they are one. What it moved, for its Undo. Blocking.
    fn join_labels(&self, tx: &CatalogueTx, from: i64, into: i64) -> Result<Option<crate::label_join::LabelJoined>>;

    /// A label join's Undo (MATCH.8 (e)), in one IMMEDIATE transaction (`label_join::unjoin`). False, nothing done: `from` is no
    /// longer joined into `into` (a change on top, CP5). Blocking.
    fn unjoin_labels(&self, tx: &CatalogueTx, joined: &crate::label_join::LabelJoined) -> Result<bool>;

    /// What a label join's Change `change` moved, kept for its Undo (`data`, the command's own JSON). Blocking.
    fn keep_label_join(&self, tx: &CatalogueTx, change: i64, data: &str) -> Result<()>;

    /// What a label join's Change moved, where it is still kept. Blocking.
    fn label_join_kept(&self, change: i64) -> Result<Option<String>>;

    /// A label join undone: what it moved let go. Blocking.
    fn forget_label_join(&self, tx: &CatalogueTx, change: i64) -> Result<()>;
}

/// What a subject is known by at each source.
pub trait CatalogueReferences {
    /// The MusicBrainz releases had records hold where their files name none (T-CRED-24: a match's, a hand's pick, a list's): the
    /// works pass asks them too, with its one question, at its pace. Blocking.
    fn held_releases(&self) -> Result<Vec<String>>;

    /// Whether a had record holds `release` where its files name none (`held_releases` holds it, SCENARIOS-RN2 RN2.3: asked for one
    /// subject): the works round reads its facts. Blocking.
    fn release_held_by_had(&self, release: &str) -> Result<bool>;

    /// The search hits the rule confirms, and those it lets go of (SCENARIOS-RV AC1-AC11), for the records `over` names, each folder's
    /// library by `kinds`. How many references changed. Blocking.
    fn confirm_paired(&self, over: holding::ConfirmOver<'_>, kinds: &[(i64, cratarr_domain::settings::LibraryKind)]) -> Result<usize>;

    /// The records (`al-<n>`; `only`: that one alone) that hold a reference of their own at any source, a search's too, confirmed
    /// or not (issue #3; the owner, 0.19.8: "No source, only when none at all", and 2026-12-20: a search hit is a source the
    /// record page shows): an album of any other shows "No source". Not RI.1's count, which still leaves a guess out. Blocking.
    fn sourced_records(&self, only: Option<&str>) -> Result<HashSet<String>>;

    /// Tests elsewhere: the records on References missing by RI.1's one rule (`issues::references_missing`), from what the catalogue
    /// keeps (no Last.fm words), with no library kinds set (folder 0 a main library, the others Incoming), by id.
    #[cfg(any(test, feature = "test-utils"))]
    fn references_missing_for_tests(&self) -> Vec<i64>;

    /// The record a Want's release group names, else the one its Bandcamp page does (W1, as `request_record_in` takes them first),
    /// on a reader: whether the Want names a record already, so its album need not be read to name one. Blocking.
    fn record_named_by(&self, group: Option<&str>, page: Option<&str>) -> Result<Option<i64>>;

    /// What references name here (C57: Beyond's rows), on one reader; nothing made or tied. Each album reference's record as merged
    /// now, as a row opened finds it (`found_by_reference`), else the record the house has of its names that an open of it joins
    /// (F11.2, `had_by_names_in`), never a record not had by a name, and those records read as the lists read them (the one
    /// had rule's holder); for one no record holds, the had record its artist and title point at, as the had rule's names clause
    /// holds a record (`held_by_names_in`, Z6), the names read once for all; each artist reference's artist, and whether the
    /// library has albums by them (`LIBRARY_ARTISTS`). Each album as (its reference, its artist, its title). Blocking.
    fn by_reference(&self, albums: &[(cratarr_catalogue::catalogue::identity::Ref, &str, &str)], artists: &[cratarr_catalogue::catalogue::identity::Ref]) -> Result<records::ByReference>;

    /// What a subject is known by at each source, by source and kind. Blocking.
    fn references_of(&self, subject: &str) -> Result<Vec<(cratarr_catalogue::catalogue::identity::Ref, records::ReferenceRow)>>;

    /// A subject's reference, kept, and whether it is the subject's now. Found again, it stays as first found, but for a surer way
    /// (`files` over `link` over `search`, the hand over all). One a source gives to one subject alone (a release, an album page, an
    /// artist, a label) that another subject holds stays there, unless this is by hand: a link pasted names what it names, and the
    /// other lets go of it. Blocking.
    /// A subject's references of one source and kind that a search found, let go of (F14.3 (c): a Bandcamp page searched for before
    /// MusicBrainz's link alone). How many. Blocking.
    fn let_go_searched(&self, tx: &CatalogueTx, subject: &str, source: &str, kind: &str) -> Result<usize>;

    fn set_reference(&self, tx: &CatalogueTx, subject: &str, r: &cratarr_catalogue::catalogue::identity::Ref, how: &str) -> Result<bool>;

    /// A subject's references of `source` found by guessing, made the hand's (0.14's "That's it", SCENARIOS-RV AC10): sure, as the
    /// card's Confirm makes one, so the rule that confirms and lets go of search hits never undoes a human's word. `how` alone
    /// changes: no give-back (RG3) follows. How many. Blocking.
    fn confirm_reference(&self, tx: &CatalogueTx, subject: &str, source: &str) -> Result<usize>;

    /// 0.14's "Checked by hand": its own facts are the record's reference. Blocking.
    fn set_checked_by_hand(&self, tx: &CatalogueTx, record: i64, checked: bool) -> Result<()>;

    /// The subjects a reference names: one, for a release, an album page, an artist or a label; for a release group or a master,
    /// every record of it (G1). None: no subject known by it. Blocking.
    fn subject_of(&self, r: &cratarr_catalogue::catalogue::identity::Ref) -> Result<Vec<String>>;
}

/// A record's tracklists: kept, picked, which counts, when read.
pub trait CatalogueTracklists {
    /// The records whose list an administrator picked by hand (`lists::pick_in`'s, the only ones a holding counts "of N" by: HD12).
    /// On a reader. Blocking.
    fn records_picked(&self) -> Result<std::collections::HashSet<i64>>;

    /// A list kept for `record` under the reference it was read for (VR7 (b)), at `at`. Blocking.
    fn keep_list(&self, tx: &CatalogueTx, record: i64, r: &Reference, tracks: &[RefTrack], at: i64) -> Result<()>;

    /// The list found by a record's `names` (`facts::by_names`, DSC-4), and what it was read from: no reference's. On a reader. Blocking.
    fn list_by_name(&self, record: i64, names: &str) -> Result<Option<(Reference, Vec<RefTrack>)>>;

    /// A list found by a record's `names` kept, read `from` there, at `at`. Blocking.
    fn keep_list_by_name(&self, tx: &CatalogueTx, record: i64, names: &str, from: &Reference, tracks: &[RefTrack], at: i64) -> Result<()>;

    /// One reference's list let go of (VR23 (b), (c)): another reference's of the same source stays. Blocking.
    fn forget_list(&self, tx: &CatalogueTx, record: i64, r: &Reference) -> Result<()>;

    /// An administrator's pick, named by its reference (VR5, VR14; FA6), or Reset (none): chosen none, nothing worked out in its
    /// place (VR10). Whether it changed. Blocking.
    fn pick_list(&self, tx: &CatalogueTx, record: i64, r: Option<&Reference>) -> Result<bool>;

    /// The record due its read on the schedule (RV12 (d)), one at a time, oldest first: not had, not merged or retired, holding a
    /// reference that is no guess (a guess's list is never read: VR8) and no Bandcamp page (no job reads Bandcamp: decision 0109;
    /// a record whose only reference is Bandcamp's is read at its next open), whose newest kept list was read before `since` or none was,
    /// and whose last scheduled read (`facts`' `read`) was before `since` too, so a record whose sources answer nothing is not
    /// picked every tick. None: nothing is due. Blocking.
    fn due_for_read(&self, since: i64) -> Result<Option<i64>>;

    /// A record's pick, named by its reference: the hand's alone (VR5). On a reader. Blocking.
    fn picked(&self, record: i64) -> Result<Option<Reference>>;

    /// Each source's tracklist of a record, as kept, by source. On a reader. Blocking.
    fn reference_tracks(&self, record: i64) -> Result<Vec<(String, Vec<RefTrack>)>>;

    /// A record's other masters at `r`'s source let go of, each with the list read by it, for a master pasted by hand: those a search
    /// or a link found; one pasted before stays. Blocking.
    fn let_go_masters(&self, tx: &CatalogueTx, record: i64, r: &Ref) -> Result<()>;

    /// Records waiting for their certain match's list (0.17's step, `lists_to_read`), those tried least first, then the oldest:
    /// (record, release), up to `n`. Blocking.
    fn lists_to_read(&self, n: usize) -> Result<Vec<(i64, String)>>;

    /// A record's list read (or none to read): it waits no more. Blocking.
    fn list_read(&self, tx: &CatalogueTx, record: i64) -> Result<()>;

    /// A question for a record's list failed: counted, and the record let go of at the `most`th, so a release that always
    /// fails lets the rest through and goes on Health's item. Whether it was let go of. Blocking.
    fn list_failed(&self, tx: &CatalogueTx, record: i64, most: i64) -> Result<bool>;

    /// A source's tracklist of a record, in place of what it gave before, kept on the record it is now (F1.10): a list read while
    /// its record was merged lands on the merge's end, followed in the one transaction that keeps it. Blocking.
    fn set_reference_tracks(&self, tx: &CatalogueTx, record: i64, source: &str, tracks: &[RefTrack]) -> Result<()>;

    /// Which source's tracklist counts for a record (none: none does). By hand, it is chosen, and taken back with none, so it is
    /// worked out again. Worked out, it never takes the place of one chosen by hand: the hand comes first (0.14). Whether it was
    /// written. Blocking.
    fn set_counting(&self, tx: &CatalogueTx, record: i64, source: Option<&str>, by_hand: bool) -> Result<bool>;
}

/// Which copies of a record are here.
pub trait CatalogueHoldings {
    /// The live records that may be editions of `record` (F12.1, `edition_groups` tells which are): those holding one of its
    /// MusicBrainz release groups, and those an artist credited on it is credited on whose title has its title's key. In id order.
    /// Blocking.
    fn editions_near(&self, record: i64) -> Result<Vec<i64>>;

    /// Each record's copies by the present rule, paired with the lists it keeps, and its shortest list, each catalogue folder's
    /// library as `library` says. On a reader, in one read transaction (HD14). Blocking.
    fn copies_of(&self, records: &[i64], library: &dyn Fn(i64) -> Library) -> Result<HashMap<i64, holding::Copies>>;

    /// What requests read of their records (`requested`) and the copies their holders hold (`copies_held`), on one reader in one
    /// read transaction (R16: the Albums page asks for every open request while builds run; HD14). By the asked record. Blocking.
    fn requested_held(
        &self,
        records: &[i64],
        library: &dyn Fn(i64) -> Library,
    ) -> Result<(HashMap<i64, crate::discography_catalogue::records::Requested>, HashMap<i64, holding::Copies>)>;

    /// As `copies_of`, for records asked as (the record, its holder): the holder's copies (the record whose files they are, R13),
    /// paired with the asked record's lists, else its holder's. By the asked record. Blocking.
    fn copies_held(&self, asked: &[(i64, i64)], library: &dyn Fn(i64) -> Library) -> Result<HashMap<i64, holding::Copies>>;

    /// Which of these records hold a present file in a catalogue folder the viewer has on (`off` the ones switched off): what they have
    /// of them in the place's set (SCENARIOS-DC3 LBL.1, `holding()` by the set). On a reader. Blocking.
    fn held_in_set(&self, records: &[i64], off: &[i64]) -> Result<std::collections::HashSet<i64>>;

    /// The records with present files in any of these catalogue folders (an Incoming library's arrivals, F53.7's job). On a reader.
    /// Blocking.
    fn records_held_in(&self, folders: &[FolderKey]) -> Result<Vec<i64>>;

    /// A record's present files by catalogue folder, as the one pairing reads them (the holding's reader): what an arrival's row
    /// pairs its copy by (F53.10). On a reader. Blocking.
    fn copy_files(&self, record: i64) -> Result<BTreeMap<i64, Vec<cratarr_domain::facts::Present>>>;

    /// Of these records, those holding a copy whose every present file lies under a placement made for that record (K7, P45: a
    /// download placed for a record that had none), merges followed; a record with a copy of its own beside it, or none at all, is
    /// not one. By the ids asked. Blocking.
    fn only_placed_copies(&self, records: &[i64]) -> Result<std::collections::HashSet<i64>>;

    /// The other live records of each of these records' names (folded as the had rule folds them, `names_of`) with a present file in
    /// one of `folders`, by record, the oldest first: what an Incoming copy of a record kept nowhere else may be a copy of all the
    /// same, split from it only by missing tags (RF2). By the names each row keeps (Y12), a row not folded yet folded here and never
    /// written; on a reader, never the writer's lock: the Library and Health ask it of every copy waiting. Blocking.
    fn editions_of(&self, records: &[i64], folders: &[FolderKey]) -> Result<std::collections::HashMap<i64, Vec<i64>>>;
}

/// Where a copy goes and what its files are named by.
pub trait CataloguePlacing {
    /// The tags a main library's template names the copy at `dir` in catalogue folder `folder` by (COU.15): each music file's path
    /// inside `dir`, in path order, with its names from the record's facts. `deciding`: the catalogue folders whose copies decide a
    /// record's tracks (the main libraries'); `title`: the record's title set by hand, by its id; `served`: each artist's served name
    /// by id, where the library serves one; `library`: each folder's library, as the holding reads it. Changes nothing. Blocking.
    fn names_from_record(
        &self,
        folder: FolderKey,
        dir: &str,
        deciding: &[i64],
        title: &dyn Fn(i64) -> Option<String>,
        served: &dyn Fn(&[i64]) -> HashMap<i64, String>,
        library: &dyn Fn(i64) -> Library,
    ) -> Result<Vec<(String, cratarr_domain::naming::Tags)>>;

    /// A record's facts as the gate names its files by: its credit (each artist by the name the library serves, else the
    /// catalogue's), its title (the hand's first), its year by the one rule, and the lists its files pair with (the pick, else every
    /// kept list that is no guess). Blocking.
    fn record_names(&self, record: i64, title: &dyn Fn(i64) -> Option<String>, served: &dyn Fn(&[i64]) -> HashMap<i64, String>, library: &dyn Fn(i64) -> Library) -> Result<RecordNames>;

    /// The album a fetcher placed in `dir` of catalogue folder `folder` is `record` (C50, `wanted_record`), said only once the
    /// fetcher's gate has accepted its files: when the record pass meets it as a new album, in `dir` or a folder under it (a
    /// download's discs), its tracks are given to that record, a record not had, and the expectation is used up. Forgotten a
    /// week after it was last said: a fetcher says it again once its last file has landed (F9). One record per folder: another
    /// record's expectation, still waiting, is never taken over (logged; false). Blocking.
    fn expect_record(&self, tx: &CatalogueTx, folder: FolderKey, dir: &str, record: i64) -> Result<bool>;

    /// COU.18 (T-COU-16, T-WM-3): a copy Cratarr places, said before its files appear: its placing folder `dir` in catalogue folder
    /// `folder`, and the record it was fetched for. Its files are gathered by it and join that record by it (WM.8), for good. A
    /// later placing of the same folder says it again. Blocking.
    fn place_copy(&self, tx: &CatalogueTx, folder: FolderKey, dir: &str, record: i64) -> Result<()>;

    /// The record the album a fetcher placed in `dir` (as Cratarr sees it) went to, once a record pass has read it (X4): the one
    /// most of its present tracks are on, followed through merges, of the files that came at `since` or after (Y10: an album that came
    /// to the folder before the placing is not its). None before then. Blocking.
    fn record_placed_in(&self, dir: &std::path::Path, since: i64) -> Result<Option<i64>>;
}

/// A record itself: read, made, merged, its facts as said.
pub trait CatalogueRecordRows {
    /// What `source` says of `record`'s `fact` now, read for the reference `of` (`of_ref`; '' for a fact no reference gives) at
    /// `at`: its row, its earlier value replaced (one row a source and reference); `value` none where it was asked and has none
    /// (VR3). Blocking.
    #[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
    fn said(&self, tx: &CatalogueTx, record: i64, fact: &str, source: &str, of: &str, value: Option<&str>, at: i64) -> Result<()>;

    /// Every source's value of a record's facts, by fact, source and reference. On a reader. Blocking.
    fn facts_said(&self, record: i64) -> Result<Vec<facts::Said>>;

    /// What a record's views read of it (SCENARIOS-DC1 HD14: one read for one view), on one reader in one read transaction: the
    /// record it is now (a merged one's end, RV3), its credits and labels, its copies by the present rule with their quality, and
    /// its Bandcamp page. None: no such record, or one forgotten (RV4). Blocking.
    fn record_read(&self, id: i64, library: &dyn Fn(i64) -> Library) -> Result<Option<holding::RecordRead>>;

    /// Every live record as its issues read it (`only`: that record alone), by id. `sure` says which folders hold a sure copy (no
    /// Incoming arrival not yet added). Blocking.
    fn issues_known(&self, only: Option<i64>, sure: &dyn Fn(i64) -> bool) -> Result<Vec<issues_known::RecordKept>>;

    /// What an id from before 0.16 is now, for a link or a seed kept elsewhere: an album's by what one copy was known by, an
    /// artist's or a track's. None for an id that did not move. Blocking.
    fn named_now(&self, old: &str) -> Option<String>;

    /// Whether a track in use has no record yet, or is back from retirement and not yet held against its album: only then,
    /// or with a stray in an album (`AlbumCopy::split`), is [`Self::assign_records`] worth its reading. Blocking.
    /// On a reader (S4.12: on the writer it held every write up to 40 s in the gate).
    fn records_unsettled(&self) -> bool;

    /// `records_unsettled` of the tracks a present file holds (S4.14): what a build where it changed must leave to a whole
    /// build. A track no file holds any more is no copy's, so no build gives it a record: production's catalogue keeps 57 such,
    /// and with them `records_unsettled` is always so, and no build would be made from the marks. On a reader. Blocking.
    fn records_unsettled_held(&self) -> bool;

    /// A build is about to read the albums it gives [`Self::assign_records`]: what it reads half way is no better for the
    /// action ending before it gets there, and a read takes seconds.
    fn reading_albums(&self);

    /// These records as requests read them (R16, F5), on one reader connection and never under the writer's lock, which a build
    /// holds for its whole record pass: each followed through its merges, then read as the pages read records (`read_records_in`:
    /// rows and references in one query each, holders by the had rule in a few). By the id asked; one not known is left out.
    /// Blocking.
    fn requested(&self, records: &[i64]) -> Result<std::collections::HashMap<i64, records::Requested>>;

    /// A record by its id for life: had or not, retired or not, and where it was merged into another (G3), that one, so an id
    /// any page or list keeps answers for good. None: no such id. Blocking.
    fn record(&self, id: i64) -> Result<Option<records::RecordRow>>;

    /// The type each record's album was built with (RF1, `Library::record_types`), kept on its record (`records.typed`): what the had
    /// rule classes a had record by (`records::classes_of`), its type set by hand and an incomplete album's whole release with it.
    /// Only a type that changed is written; a row of an artist's list joined to the record by its names alone whose kind the new type
    /// contradicts is given back its own record (F2.9-hand, the owner: "Your hand wins", `records::give_back_joins_in`). How many
    /// changed. Blocking.
    fn keep_types(&self, tx: &CatalogueTx, types: &[(i64, String)]) -> Result<usize>;

    /// Two records found to be one (G3, OQ13 (a)): the one with copies keeps its id, else the older; the other answers through
    /// `merged_into` for good. The id kept. Blocking.
    fn merge(&self, tx: &CatalogueTx, a: i64, b: i64) -> Result<i64>;

    /// What a page's read of a record not had's list says besides its list (F15.1, F18.2), in one IMMEDIATE transaction. The master of
    /// the Discogs release `read` (`also`) is kept in the release memory (`discogs_masters`) and joined: a live record not had of that
    /// master (holding it, or a release the memory gives it) is one record with this one, the newer merged into the older, unless a
    /// release group says two (0100: then neither takes it); else the record holds it (`link`). One holding another master keeps its
    /// own (said in the log: never two masters on one record, no split); a had record takes nothing by the memory (Q8). The release's
    /// artists (`artists`: a reference, a name, and whether the name may decide) credit it where nobody is credited on it yet
    /// (`credit_release_in`). The record it is now. Blocking.
    fn learn_from_read(&self, tx: &CatalogueTx, record: i64, read: &cratarr_catalogue::catalogue::identity::Ref, also: &[cratarr_catalogue::catalogue::identity::Ref], artists: &[(cratarr_catalogue::catalogue::identity::Ref, String, bool)]) -> Result<i64>;

    /// The record an album asked for is, found or made (`request_record_in`, C49a), opened now in the same transaction (Z5): the
    /// forgetting gathers what keeps a record, the requests among them, before its own transaction, so a record a Want names
    /// meanwhile is kept by its opening. Blocking.
    fn record_for_request(&self, tx: &CatalogueTx, w: &records::Wanted) -> Result<i64>;
}

/// The daily pass: what nothing keeps is let go.
pub trait CatalogueForgetting {
    /// The rows their lists last named six months ago or more, let go of at `now` (RT01, as a record not had nobody saw). How many.
    /// A job's, in turns (H3: one delete held the writer 25 s on production): `FORGET_SLICE` rows a part, so a request's write
    /// waits one turn at most. Blocking.
    fn forget_quiet_rows(&self, now: i64, job: &cratarr_core::run::job::Job) -> Result<usize>;

    /// The labels kept by nothing, forgotten at `now` (LBL.9, T-DC3-33), in one transaction, as the domain's `forgotten` decides: no
    /// record tied to one, a day after it was made or after its last tie went (`labels_bare`), but for `protected` (what the user data
    /// or a store names by its id: a heart, an Out entry, a crate condition, a kept item; gathered outside the catalogue). The
    /// references a label holds don't keep it. Each goes with its references, its kept rows and reads and what a source said of it, and
    /// leaves a tombstone (`forgotten`, `la-<n>`); its id is never given again, and its number stays its key's (`label_numbers_given`),
    /// so it is never given again either. The ids forgotten. Blocking.
    fn forget_quiet_labels(&self, tx: &CatalogueTx, now: i64, protected: &BTreeSet<i64>) -> Result<Vec<i64>>;

    /// The labels' rows and reads kept longer than `ROWS_KEPT` before `now` let go of (C56, RT01's daily pass): a label opened
    /// again reads its lists anew. How many rows. Blocking.
    fn forget_label_rows(&self, tx: &CatalogueTx, now: i64) -> Result<usize>;

    /// The records not had that nothing keeps, forgotten at `now` (RT01), in one transaction: those `FORGETTABLE` names, but
    /// for `protected` (every request's record, whatever its status, and Soulseek's items', gathered outside the catalogue).
    /// Each goes with its references, credits and lists, and leaves a tombstone (`forgotten`); its id is never given again. A
    /// shared name (X9) whose record is gone, however it went, goes too. The first pass starts the clock of what was not seen
    /// since 0.17 (`RETENTION_FROM`). The ids forgotten. Blocking.
    fn forget_quiet(&self, tx: &CatalogueTx, now: i64, protected: &std::collections::BTreeSet<i64>) -> Result<Vec<i64>>;

    /// The kept lists of records not had that nothing keeps (RT01b, `UNKEPT`), let go of at `now` where read thirty days before
    /// and the record not opened since, but for `protected` (a request's record and a Soulseek item's: they are judged by
    /// them). A list let go of is read again when it is asked for (`references::tracklist`); the record's count stays, so its
    /// source is read. How many lists. Blocking.
    fn forget_quiet_lists(&self, tx: &CatalogueTx, now: i64, protected: &std::collections::BTreeSet<i64>) -> Result<usize>;

    /// The artists left with nothing, forgotten at `now` (RT01b), in one transaction: those `ARTISTS_FORGETTABLE` names (a day
    /// after their last credit went, Z10), but for `protected` (a track's credit, what the user data or a store names, gathered
    /// outside the catalogue). Each goes with their references and leaves a tombstone (`forgotten`, `ar-<n>`); their id is never
    /// given again, and a name credited again is given a new one. Their number among the artists of their name stays theirs (C55,
    /// `artist_numbers`), so it is never given again either. The ids forgotten. Blocking.
    fn forget_quiet_artists(&self, tx: &CatalogueTx, now: i64, protected: &std::collections::BTreeSet<i64>) -> Result<Vec<i64>>;
}

impl CatalogueArtists for Catalogue {
    fn artist_for(&self, tx: &CatalogueTx, name: &str) -> Result<i64> {
        // SE1: found or made, the artist with its number, in one transaction.
        match artists::artist_by_key(tx, &cratarr_domain::identity::artist_key(name))? {
            Some(id) => Ok(id),
            None => crate::artists::give_artist(tx, name, now()),
        }
    }

    fn artist_apart(&self, tx: &CatalogueTx, name: &str) -> Result<i64> {
        crate::artists::give_artist(tx, name, now())
    }

    fn keep_artist_said(&self, tx: &CatalogueTx, artist: ArtistId, source: &str, name: Option<&str>, at: i64) -> Result<bool> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let name = name.map(str::trim).filter(|n| !n.is_empty());
        // MATCH.9: an answer for an artist joined into another since it was asked is dropped, never kept on its tombstone (the one it
        // went into is asked at its own read).
        if !tx.prepare_cached("SELECT 1 FROM artists WHERE id = ?1 AND merged_into IS NULL")?.exists([artist.number()])? {
            return Ok(false);
        }
        let was: Option<(Option<String>, i64)> = tx.prepare_cached("SELECT name, at FROM artist_said WHERE artist = ?1 AND source = ?2")?.query_row(params![artist.number(), source], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        // The same answer read again keeps its time, a name (the same by `one_name`, agreement's one rule) or none (the print
        // unchanged, nothing built); a name after none, none after a name, another name, or a first answer is said from `at`.
        let since = match (&was, name) {
            (Some((Some(was), since)), Some(name)) if cratarr_domain::identity::one_name(was, name) => *since,
            (Some((None, since)), None) => *since,
            _ => at,
        };
        tx.prepare_cached(
            "INSERT INTO artist_said (artist, source, name, at, read_at) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (artist, source) DO UPDATE SET name = excluded.name, at = excluded.at, read_at = excluded.read_at",
        )?
        .execute(params![artist.number(), source, name, since, at])?;
        let changed = artists::names_again(tx)?.contains(&artist.number());
        // The library told at once, so every reader names it so (a name the same as before builds nothing: its print is unchanged).
        self.told_after_commit(tx);
        Ok(changed)
    }

    fn artist_said_at(&self, artist: ArtistId, source: &str) -> Result<Option<i64>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        Ok(self.reader()?.prepare_cached("SELECT read_at FROM artist_said WHERE artist = ?1 AND source = ?2")?.query_row(params![artist.number(), source], |r| r.get(0)).optional()?)
    }

    fn set_hand_name(&self, tx: &CatalogueTx, artist: ArtistId, name: Option<&str>, who: Option<&AccountId>, change: Option<i64>, at: i64) -> Result<Option<String>> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let before: Option<String> = tx.prepare_cached("SELECT name FROM artist_said WHERE artist = ?1 AND source = 'hand'")?.query_row([artist.number()], |r| r.get(0)).optional()?.flatten();
        match name {
            Some(n) => {
                tx.prepare_cached(
                    "INSERT INTO artist_said (artist, source, name, at, read_at, who, change) VALUES (?1, 'hand', ?2, ?3, ?3, ?4, ?5)
                         ON CONFLICT (artist, source) DO UPDATE SET name = excluded.name, at = excluded.at, read_at = excluded.read_at, who = excluded.who, change = excluded.change",
                )?
                .execute(params![artist.number(), n, at, who.map(AccountId::as_str), change])?;
            }
            None => {
                tx.prepare_cached("DELETE FROM artist_said WHERE artist = ?1 AND source = 'hand'")?.execute([artist.number()])?;
            }
        }
        artists::names_again(tx)?;
        self.told_after_commit(tx);
        Ok(before)
    }

    fn hand_name(&self, artist: ArtistId) -> Result<Option<(String, Option<i64>)>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        self.catalogue_file().read_blocking("hand_name", |c| Ok(c
            .prepare_cached("SELECT name, change FROM artist_said WHERE artist = ?1 AND source = 'hand' AND name IS NOT NULL")?
            .query_row([artist.number()], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?))
    }

    fn name_said(&self, artist: ArtistId) -> Result<(artists::NameSaid, Vec<String>)> {
        let read = |db: &Connection| -> Result<(artists::NameSaid, Vec<String>)> {
            let all = artists::names_said(db, None)?;
            let held: Vec<(i64, &str)> = all
                .iter()
                .flat_map(|(a, s)| s.files.iter().map(move |f| (*a, f.0.as_str())).chain(s.said.iter().filter_map(move |x| x.name.as_deref().map(|n| (*a, n)))))
                .collect();
            let others = cratarr_domain::identity::held_by_others(&held).remove(&artist.number()).unwrap_or_default();
            Ok((all.get(&artist.number()).cloned().unwrap_or_default(), others))
        };
        read(&*self.reader()?)
    }

    fn artist_state(&self, artist: ArtistId) -> Result<artists::ArtistState> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<artists::ArtistState> {
            if let Some(into) = db.prepare_cached("SELECT merged_into FROM artists WHERE id = ?1")?.query_row([artist.number()], |r| r.get::<_, Option<i64>>(0)).optional()? {
                return Ok(match into {
                    Some(into) => artists::ArtistState::Merged { into },
                    None => artists::ArtistState::Known,
                });
            }
            let since: Option<i64> = db.prepare_cached("SELECT at FROM forgotten WHERE subject = ?1")?.query_row([ids::artist(artist.number())], |r| r.get(0)).optional()?;
            Ok(since.map_or(artists::ArtistState::Never, |since| artists::ArtistState::Forgotten { since }))
        };
        read(&*self.reader()?)
    }

    fn artist_by_reference(&self, tx: &CatalogueTx, r: &cratarr_catalogue::catalogue::identity::Ref, name: &str, how: &str, sure: bool) -> Result<i64> {
        let artist = artists::by_reference_in(tx, r, name, how, sure, now())?;
        Ok(artist)
    }

    fn artist_numbers(&self, artists: &[ArtistId]) -> Result<HashMap<i64, i64>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        if artists.is_empty() {
            return Ok(HashMap::new());
        }
        let read = |db: &Connection| -> Result<HashMap<i64, i64>> {
            let ids = artists.iter().map(|a| a.number().to_string()).collect::<Vec<_>>().join(",");
            let mut st = db.prepare(&format!("SELECT artist, number FROM artist_numbers WHERE artist IN ({ids})"))?;
            let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        };
        read(&*self.reader()?)
    }

    fn artist_named(&self, artist: ArtistId) -> Result<Option<artists::Named>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<Option<artists::Named>> {
            let mut st = db.prepare_cached(
                "SELECT a.name, n.number, EXISTS (SELECT 1 FROM artists b WHERE b.key = a.key AND b.id <> a.id)
                 FROM artists a LEFT JOIN artist_numbers n ON n.artist = a.id WHERE a.id = ?1",
            )?;
            Ok(st.query_row([artist.number()], |r| Ok(artists::Named { id: artist.number(), name: r.get(0)?, number: r.get(1)?, namesakes: r.get(2)? })).optional()?)
        };
        read(&*self.reader()?)
    }

    fn here_with_namesakes(&self, artists: &[ArtistId]) -> Result<Vec<cratarr_domain::identity::Here>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        if artists.is_empty() {
            return Ok(Vec::new());
        }
        let read = |db: &Connection| -> Result<Vec<cratarr_domain::identity::Here>> {
            let list = artists.iter().map(|a| a.number().to_string()).collect::<Vec<_>>().join(",");
            let mut st = db.prepare(&format!("SELECT id, name FROM artists WHERE merged_into IS NULL AND key IN (SELECT key FROM artists WHERE id IN ({list})) ORDER BY id"))?;
            let named: Vec<(i64, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
            let mut refs = db.prepare_cached("SELECT source, value FROM \"references\" WHERE subject = ?1 AND kind = 'artist' ORDER BY source, value")?;
            let mut out = Vec::with_capacity(named.len());
            for (id, name) in named {
                let held = refs.query_map([ids::artist(id)], |r| Ok(cratarr_domain::identity::Held { source: r.get(0)?, value: r.get(1)? }))?.collect::<rusqlite::Result<_>>()?;
                out.push(cratarr_domain::identity::Here { id, name, refs: held });
            }
            Ok(out)
        };
        read(&*self.reader()?)
    }

    fn aliases_of(&self, artist: ArtistId) -> Result<Vec<String>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<Vec<String>> {
            let mut st = db.prepare_cached("SELECT min(name) FROM artist_relations WHERE artist = ?1 AND kind = 'alias' GROUP BY ref ORDER BY min(name)")?;
            Ok(st.query_map([artist.number()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
        };
        read(&*self.reader()?)
    }

    fn keep_relations(&self, tx: &CatalogueTx, artist: ArtistId, source: &str, found: &[cratarr_domain::relations::Found], at: i64) -> Result<cratarr_domain::relations::Diff> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let kept = crate::discography_catalogue::relations_said_in(tx, artist, source)?;
        let diff = cratarr_domain::relations::diff(&kept, found);
        if diff.is_empty() {
            return Ok(diff);
        }
        for (kind, reference) in &diff.gone {
            tx.prepare_cached("DELETE FROM artist_relations WHERE artist = ?1 AND kind = ?2 AND ref = ?3 AND source = ?4")?.execute(params![artist.number(), kind.as_str(), reference, source])?;
        }
        for f in &diff.new {
            tx.prepare_cached("INSERT OR REPLACE INTO artist_relations (artist, kind, ref, name, past, source, at, namesake) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)")?
                .execute(params![artist.number(), f.kind.as_str(), f.reference(), f.name, f.past, source, at, f.namesake])?;
        }
        for f in &diff.changed {
            tx.prepare_cached("UPDATE artist_relations SET name = ?5, past = ?6, namesake = ?7 WHERE artist = ?1 AND kind = ?2 AND ref = ?3 AND source = ?4")?
                .execute(params![artist.number(), f.kind.as_str(), f.reference(), source, f.name, f.past, f.namesake])?;
        }
        let aliases = |k: &cratarr_domain::relations::Kind| *k == cratarr_domain::relations::Kind::Alias;
        if diff.gone.iter().any(|(k, _)| aliases(k)) || diff.new.iter().chain(&diff.changed).any(|f| aliases(&f.kind)) {
            self.told_after_commit(tx);
        }
        Ok(diff)
    }

    fn relations_of(&self, artist: ArtistId) -> Result<(Vec<cratarr_domain::relations::Row>, Vec<cratarr_domain::identity::Here>)> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        use cratarr_domain::identity::{Held, Here};
        let read = |db: &Connection| -> Result<(Vec<cratarr_domain::relations::Row>, Vec<Here>)> {
            let mut st = db.prepare_cached("SELECT kind, ref, name, namesake, past, source FROM artist_relations WHERE artist = ?1 AND kind <> 'alias' ORDER BY kind, ref, source")?;
            let mut rows = Vec::new();
            for row in st.query_map([artist.number()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, bool>(3)?, r.get::<_, bool>(4)?, r.get::<_, String>(5)?)))? {
                let (kind, reference, name, namesake, past, source) = row?;
                if let Some(kind) = cratarr_domain::relations::Kind::parse(&kind) {
                    rows.push(cratarr_domain::relations::Row { kind, reference, name, namesake, past, source });
                }
            }
            let mut ids: BTreeSet<i64> = BTreeSet::new();
            for key in cratarr_domain::identity::keys_of(rows.iter().map(|r| r.name.as_str())) {
                let mut named = db.prepare_cached("SELECT id FROM artists WHERE key = ?1 AND merged_into IS NULL")?;
                for a in named.query_map([key], |r| r.get::<_, i64>(0))? {
                    ids.insert(a?);
                }
            }
            for r in &rows {
                if let Some((source, value)) = r.reference.split_once(':') {
                    let mut held = db.prepare_cached("SELECT subject FROM \"references\" WHERE source = ?1 AND kind = 'artist' AND lower(value) = lower(?2)")?;
                    for s in held.query_map(params![source, value], |r| r.get::<_, String>(0))? {
                        ids.extend(ids::artist_number(&s?));
                    }
                }
            }
            let mut here = Vec::new();
            for id in ids {
                let Some(name): Option<String> = db.prepare_cached("SELECT name FROM artists WHERE id = ?1 AND merged_into IS NULL")?.query_row([id], |r| r.get(0)).optional()? else { continue };
                let mut refs = db.prepare_cached("SELECT source, value FROM \"references\" WHERE subject = ?1 AND kind = 'artist' ORDER BY source, value")?;
                let refs = refs.query_map([ids::artist(id)], |r| Ok(Held::new(&r.get::<_, String>(0)?, &r.get::<_, String>(1)?)))?.collect::<rusqlite::Result<_>>()?;
                here.push(Here { id, name, refs });
            }
            Ok((rows, here))
        };
        read(&*self.reader()?)
    }

    fn aliases_by_artist(&self) -> Result<HashMap<i64, Vec<String>>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<HashMap<i64, Vec<String>>> {
            let mut st = db.prepare(
                "SELECT r.artist, min(r.name) FROM artist_relations r JOIN artists a ON a.id = r.artist
                 WHERE r.kind = 'alias' AND a.merged_into IS NULL GROUP BY r.artist, r.ref ORDER BY r.artist, min(r.name)",
            )?;
            let mut out: HashMap<i64, Vec<String>> = HashMap::new();
            for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
                let (artist, name) = row?;
                out.entry(artist).or_default().push(name);
            }
            Ok(out)
        };
        read(&*self.reader()?)
    }

    fn artists_shown(&self) -> Result<Vec<(String, String)>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<Vec<(String, String)>> {
            let mut st = db.prepare("SELECT id, name FROM artists WHERE merged_into IS NULL ORDER BY id")?;
            let rows = st.query_map([], |r| Ok((ids::artist(r.get(0)?), r.get::<_, String>(1)?)))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        };
        read(&*self.reader()?)
    }

    #[cfg(any(test, feature = "test-utils"))]
    fn names_again_for_tests(&self) -> Vec<i64> {
        let mut db = self.db();
        let tx = db.transaction().unwrap();
        let changed = artists::names_again(&tx).unwrap();
        tx.commit().unwrap();
        changed
    }

    fn artist_of(&self, name: &str) -> Result<Option<i64>> {
        let key = cratarr_domain::identity::artist_key(name);
        let read = |db: &Connection| -> Result<Option<i64>> {
            match artists::artist_by_key(db, &key)? {
                Some(a) => Ok(Some(a)),
                None => crate::artists::alias_holder(db, &key),
            }
        };
        read(&*self.reader()?)
    }

    fn artist_ids(&self) -> Result<HashMap<String, i64>> {
        artists::every_artist(&*self.reader()?)
    }

    fn served_credits(&self) -> Result<Credits> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<Credits> {
            let mut credits = Credits::default();
            let mut st = db.prepare("SELECT ra.record, ra.artist, a.key, a.name, ra.phrase FROM record_artists ra JOIN artists a ON a.id = ra.artist ORDER BY ra.record, ra.position")?;
            for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, Option<String>>(4)?)))? {
                let (record, artist, key, name, phrase) = row?;
                credits.records.entry(record).or_default().push((artist, key));
                credits.phrases.entry(record).or_default().push(phrase);
                credits.names.insert(artist, name);
            }
            // NAMES.1: every artist's one name, the name fact's, as every served reader names it by its id.
            let mut st = db.prepare("SELECT id, name FROM artists WHERE merged_into IS NULL")?;
            for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
                let (artist, name) = row?;
                credits.names.insert(artist, name);
            }
            // MATCH.2: each artist's aliases, as search finds it.
            let mut st = db.prepare("SELECT artist, min(name) FROM artist_relations WHERE kind = 'alias' GROUP BY artist, ref ORDER BY artist, min(name)")?;
            for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
                let (artist, name) = row?;
                credits.aliases.entry(artist).or_default().push(name);
            }
            // MATCH.11, MATCH.12: the hand's credits, each main by the spelling it stands for.
            let mut st = db.prepare("SELECT record, replaces, artist FROM record_credit_hand ORDER BY record, position")?;
            for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))? {
                let (record, replaces, artist) = row?;
                credits.hand.entry(record).or_default().push((replaces, artist));
            }
            let mut st = db.prepare("SELECT record, after, role, artist, name, ref, phrase FROM record_credit_extra ORDER BY record, n")?;
            for row in st.query_map([], |r| {
                Ok((r.get::<_, i64>(0)?, cratarr_index::serve::library::CreditExtra { after: r.get(1)?, role: r.get(2)?, artist: r.get::<_, Option<i64>>(3)?.map(ArtistId::from_raw), name: r.get(4)?, reference: r.get(5)?, phrase: r.get(6)? }))
            })? {
                let (record, extra) = row?;
                credits.extras.entry(record).or_default().push(extra);
            }
            let mut st = db.prepare("SELECT subject, lower(value) FROM \"references\" WHERE source = 'musicbrainz' AND kind = 'artist' AND subject LIKE 'ar-%' ORDER BY subject, at, value")?;
            for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
                let (subject, mbid) = row?;
                if let Some(artist) = ids::artist_number(&subject) {
                    credits.first_mbid.entry(artist).or_insert_with(|| mbid.clone());
                    credits.musicbrainz.entry(mbid).or_insert(artist);
                }
            }
            let mut st = db.prepare("SELECT id, title FROM records WHERE merged_into IS NULL AND COALESCE(title, '') NOT IN ('', '[Unknown Album]')")?;
            for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
                let (record, title) = row?;
                credits.titles.insert(record, title);
            }
            credits.pictures = crate::discography_catalogue::covers::prints_in(db)?;
            Ok(credits)
        };
        read(&*self.reader()?)
    }

    fn artists_for(&self, tx: &CatalogueTx, names: &BTreeSet<String>) -> Result<HashMap<String, i64>> {
        let known = artists::artists_in(tx, names, now())?;
        Ok(known)
    }

    #[cfg(any(test, feature = "test-utils"))]
    fn note_artists_moved(&self, tx: &CatalogueTx) -> Result<usize> {
        let noted = artists::note_artists_moved(tx)?;
        Ok(noted)
    }

    fn artists_of_name(&self, name: &str) -> Result<Vec<i64>> {
        credit_hand::artists_of_name(&*self.reader()?, name)
    }

    fn alias_holder(&self, name: &str) -> Result<Option<i64>> {
        crate::artists::alias_holder(&*self.reader()?, &cratarr_domain::identity::artist_key(name))
    }

    fn artists_listed_unsettled(&self) -> Result<Vec<(i64, String)>> {
        let db = self.reader()?;
        let settled: HashSet<String> = db
            .prepare("SELECT subject FROM \"references\" WHERE source = 'musicbrainz' AND kind = 'artist'")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let listed: Vec<(i64, String)> = db
            .prepare("SELECT artist, value FROM artist_list_ids WHERE source = 'musicbrainz' AND kind = 'artist' ORDER BY artist, value")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(listed.into_iter().filter(|(artist, _)| !settled.contains(&ids::artist(*artist))).collect())
    }

    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn artist_known(&self, artist: ArtistId) -> Result<Option<(String, Vec<(cratarr_catalogue::catalogue::identity::Ref, records::ReferenceRow)>)>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<Option<(String, Vec<(cratarr_catalogue::catalogue::identity::Ref, records::ReferenceRow)>)>> {
            let Some(name) = db.prepare_cached("SELECT name FROM artists WHERE id = ?1")?.query_row([artist.number()], |r| r.get::<_, String>(0)).optional()? else { return Ok(None) };
            let mut st = db.prepare_cached("SELECT source, kind, value, at, how, confirmed, read_at FROM \"references\" WHERE subject = ?1 ORDER BY source, kind, value")?;
            let mut refs: Vec<(cratarr_catalogue::catalogue::identity::Ref, records::ReferenceRow)> = st
                .query_map([ids::artist(artist.number())], |r| Ok((cratarr_catalogue::catalogue::identity::Ref { source: r.get(0)?, kind: r.get(1)?, value: r.get(2)? }, records::ReferenceRow { at: r.get(3)?, how: r.get(4)?, confirmed: r.get(5)?, read_at: r.get(6)? })))?
                .collect::<rusqlite::Result<_>>()?;
            // ENT.14 (e): the ids their lists were found by, and when each list was read, kept with their rows.
            crate::discography_catalogue::artist_rows::list_known_in(db, artist, &mut refs)?;
            Ok(Some((name, refs)))
        };
        read(&*self.reader()?)
    }

    fn link_by_records(&self, only: Option<ArtistId>) -> Result<usize> {
        let named = named_by_records::named_in(&*self.reader()?, only)?;
        if named.is_empty() {
            return Ok(0);
        }
        let linked = self.file().write_blocking(|cat_tx| named_by_records::link_in(cat_tx, &named, now()))?;
        self.changed_outside_pass();
        Ok(linked)
    }

    fn library_artist_of(&self, mbid: Option<&str>, name: &str) -> Result<Option<i64>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        use cratarr_domain::identity::{Held, Here, Listed, judge_artist};
        let read = |db: &Connection| -> Result<Option<i64>> {
            let listed = Listed { name: name.trim().to_string(), refs: mbid.map(|m| Held::new("musicbrainz", &m.to_ascii_lowercase())).into_iter().collect() };
            let mut here: Vec<Here> = Vec::new();
            if let Some(m) = mbid {
                for artist in records::subjects_in(db, &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", &m.to_ascii_lowercase()))?.iter().filter_map(|s| ids::artist_number(s)) {
                    here.push(Here { id: artist, name: String::new(), refs: listed.refs.clone() });
                }
            }
            let mut st = db.prepare_cached(
                "SELECT a.id, a.name, f.value FROM artists a LEFT JOIN \"references\" f ON f.subject = 'ar-' || a.id AND f.source = 'musicbrainz' AND f.kind = 'artist'
                 WHERE a.key = ?1 AND a.merged_into IS NULL ORDER BY a.id",
            )?;
            for row in st.query_map([cratarr_domain::identity::artist_key(name.trim())], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?)))? {
                let (id, named, held) = row?;
                let at = match here.iter().position(|h| h.id == id) {
                    Some(i) => i,
                    None => {
                        here.push(Here { id, name: named, refs: Vec::new() });
                        here.len() - 1
                    }
                };
                here[at].refs.extend(held.map(|v| Held::new("musicbrainz", &v)));
            }
            let Some(artist) = judge_artist(&listed, &here).artist() else { return Ok(None) };
            let library: bool = db.prepare_cached(&format!("SELECT ?1 IN ({LIBRARY_ARTISTS})"))?.query_row([artist], |r| r.get(0))?;
            Ok(library.then_some(artist))
        };
        read(&*self.reader()?)
    }
}

impl CatalogueArtistJoins for Catalogue {
    fn id_twins_now(&self) -> Result<Vec<(i64, i64)>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let artists: Vec<(i64, String, bool)> = db
            .prepare(
                "SELECT a.id, a.name, EXISTS (SELECT 1 FROM \"references\" f WHERE f.subject = 'ar-' || a.id AND f.source = 'musicbrainz' AND f.kind = 'artist')
                 FROM artists a WHERE a.merged_into IS NULL AND NOT EXISTS (SELECT 1 FROM forgotten g WHERE g.subject = 'ar-' || a.id)",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let credited: Vec<(i64, i64)> = db.prepare("SELECT DISTINCT record, artist FROM record_artists")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(artists::id_twins(&artists, &credited))
    }

    fn join_artists(&self, tx: &CatalogueTx, from: i64, into: i64, at: i64) -> Result<Option<artists::Joined>> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let live = |a: i64| -> Result<Option<(String, String)>> {
            Ok(tx.prepare_cached("SELECT name, key FROM artists WHERE id = ?1 AND merged_into IS NULL")?.query_row([a], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
        };
        let (Some((name, key)), Some(_)) = (live(from)?, live(into)?) else { return Ok(None) };
        if from == into {
            return Ok(None);
        }
        let mut joined = artists::Joined { from, into, ..artists::Joined::default() };
        let rows: Vec<artists::CreditKept> = tx
            .prepare("SELECT record, position, how, phrase, spelled, spelled_key, files, folder, rank FROM record_artists WHERE artist = ?1 ORDER BY record")?
            .query_map([from], |r| {
                Ok(artists::CreditKept { record: r.get(0)?, position: r.get(1)?, how: r.get(2)?, phrase: r.get(3)?, spelled: r.get(4)?, spelled_key: r.get(5)?, files: r.get(6)?, folder: r.get::<_, Option<i64>>(7)?.map(FolderKey::of_row), rank: r.get(8)? })
            })?
            .collect::<rusqlite::Result<_>>()?;
        for row in rows {
            let both = tx.prepare_cached("SELECT 1 FROM record_artists WHERE record = ?1 AND artist = ?2")?.exists(params![row.record, into])?;
            if both {
                tx.prepare_cached("DELETE FROM record_artists WHERE record = ?1 AND artist = ?2")?.execute(params![row.record, from])?;
                crate::records::mains_changed(tx, row.record)?;
                joined.dropped.push(row);
            } else {
                tx.prepare_cached("UPDATE record_artists SET artist = ?3 WHERE record = ?1 AND artist = ?2")?.execute(params![row.record, from, into])?;
                crate::records::mains_changed(tx, row.record)?;
                joined.moved.push(row.record);
            }
        }
        // A hand credit naming it, and the files' credit kept beside one, name the artist it went into (MATCH.11, MATCH.12).
        for (table, into_list) in [("record_credit_hand", &mut joined.hand), ("record_credit_files", &mut joined.files_kept)] {
            *into_list = tx
                .prepare(&format!("SELECT record, position FROM {table} WHERE artist = ?1 ORDER BY record, position"))?
                .query_map([from], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            tx.execute(&format!("UPDATE {table} SET artist = ?2 WHERE artist = ?1"), params![from, into])?;
        }
        joined.references = tx
            .prepare("SELECT source, kind, value FROM \"references\" WHERE subject = ?1 ORDER BY source, kind, value")?
            .query_map([ids::artist(from)], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        tx.execute("UPDATE \"references\" SET subject = ?2 WHERE subject = ?1", params![ids::artist(from), ids::artist(into)])?;
        joined.relations = tx
            .prepare("SELECT kind, ref, source FROM artist_relations WHERE artist = ?1 ORDER BY kind, ref, source")?
            .query_map([from], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        tx.execute("UPDATE OR IGNORE artist_relations SET artist = ?2 WHERE artist = ?1", params![from, into])?;
        tx.execute("DELETE FROM artist_relations WHERE artist = ?1", [from])?;
        tx.execute("UPDATE OR IGNORE artist_relations SET ref = ?2 WHERE ref = ?1", params![ids::artist(from), ids::artist(into)])?;
        // Its name, the hand's alias of the one it went into (REL.7: search and matching only).
        let alias = format!("name:{key}");
        if tx.execute("INSERT OR IGNORE INTO artist_relations (artist, kind, ref, name, past, source, at) VALUES (?1, 'alias', ?2, ?3, 0, 'hand', ?4)", params![into, alias, name, at])? > 0 {
            joined.aliases.push(alias);
        }
        tx.execute("UPDATE artists SET merged_into = ?2 WHERE id = ?1", params![from, into])?;
        artists::names_again(tx)?;
        self.told_after_commit(tx);
        Ok(Some(joined))
    }

    fn unjoin_artists(&self, tx: &CatalogueTx, joined: &artists::Joined) -> Result<bool> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let (from, into) = (joined.from, joined.into);
        let now: Option<Option<i64>> = tx.prepare_cached("SELECT merged_into FROM artists WHERE id = ?1")?.query_row([from], |r| r.get(0)).optional()?;
        if now != Some(Some(into)) {
            return Ok(false);
        }
        tx.execute("UPDATE artists SET merged_into = NULL WHERE id = ?1", [from])?;
        for record in &joined.moved {
            tx.prepare_cached("UPDATE OR IGNORE record_artists SET artist = ?3 WHERE record = ?1 AND artist = ?2")?.execute(params![record, into, from])?;
            crate::records::mains_changed(tx, *record)?;
        }
        for row in &joined.dropped {
            tx.prepare_cached(
                "INSERT OR IGNORE INTO record_artists (record, artist, position, how, phrase, spelled, spelled_key, files, folder, rank) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            )?
            .execute(params![row.record, from, row.position, row.how, row.phrase, row.spelled, row.spelled_key, row.files, row.folder.map(FolderKey::number), row.rank])?;
            crate::records::mains_changed(tx, row.record)?;
        }
        for (source, kind, value) in &joined.references {
            tx.prepare_cached("UPDATE OR IGNORE \"references\" SET subject = ?1 WHERE subject = ?2 AND source = ?3 AND kind = ?4 AND value = ?5")?
                .execute(params![ids::artist(from), ids::artist(into), source, kind, value])?;
        }
        for (kind, r, source) in &joined.relations {
            tx.prepare_cached("UPDATE OR IGNORE artist_relations SET artist = ?1 WHERE artist = ?2 AND kind = ?3 AND ref = ?4 AND source = ?5")?.execute(params![from, into, kind, r, source])?;
        }
        for alias in &joined.aliases {
            tx.prepare_cached("DELETE FROM artist_relations WHERE artist = ?1 AND kind = 'alias' AND ref = ?2 AND source = 'hand'")?.execute(params![into, alias])?;
        }
        for (table, places) in [("record_credit_hand", &joined.hand), ("record_credit_files", &joined.files_kept)] {
            for (record, position) in places {
                tx.prepare_cached(&format!("UPDATE {table} SET artist = ?3 WHERE record = ?1 AND position = ?2 AND artist = ?4"))?.execute(params![record, position, from, into])?;
            }
        }
        // Later writes follow their references (T-DC3-35): a record its files credit by a MusicBrainz id `from` holds again is its own.
        let held: std::collections::HashSet<String> = tx
            .prepare("SELECT lower(value) FROM \"references\" WHERE subject = ?1 AND source = 'musicbrainz' AND kind = 'artist'")?
            .query_map([ids::artist(from)], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        if !held.is_empty() {
            let since: Vec<i64> = tx
                .prepare("SELECT record FROM record_artists WHERE artist = ?1 AND how = 'files'")?
                .query_map([into], |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<i64>>>()?
                .into_iter()
                .filter(|r| !joined.moved.contains(r))
                .collect();
            for record in since {
                let ids_of: Vec<String> = tx
                    .prepare_cached(
                        "SELECT g.value FROM tracks t JOIN files f ON f.track = t.id JOIN tags g ON g.folder = f.folder AND g.rel = f.rel
                             WHERE t.record = ?1 AND t.retired_at IS NULL AND g.name = 'musicbrainz_albumartistid'",
                    )?
                    .query_map([record], |r| r.get::<_, String>(0))?
                    .collect::<rusqlite::Result<_>>()?;
                if ids_of.iter().flat_map(|v| v.split([';', '/', ','])).any(|v| held.contains(&v.trim().to_lowercase())) {
                    tx.prepare_cached("UPDATE OR IGNORE record_artists SET artist = ?3 WHERE record = ?1 AND artist = ?2")?.execute(params![record, into, from])?;
                    crate::records::mains_changed(tx, record)?;
                }
            }
        }
        artists::names_again(tx)?;
        self.told_after_commit(tx);
        Ok(true)
    }

    fn keep_join(&self, tx: &CatalogueTx, change: i64, data: &str) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute("INSERT OR REPLACE INTO artist_joins (change, data) VALUES (?1, ?2)", params![change, data])?;
        Ok(())
    }

    fn keep_apart(&self, tx: &CatalogueTx, artists: &[ArtistId], change: i64, at: i64) -> Result<usize> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let mut ids: Vec<i64> = artists.iter().map(|a| a.number()).collect();
        ids.sort_unstable();
        ids.dedup();
        let mut st = tx.prepare_cached("INSERT OR IGNORE INTO artists_kept_apart (a, b, change, at) VALUES (?1, ?2, ?3, ?4)")?;
        let mut new = 0;
        for (i, a) in ids.iter().enumerate() {
            for b in &ids[i + 1..] {
                new += st.execute(params![a, b, change, at])?;
            }
        }
        Ok(new)
    }

    fn kept_apart(&self) -> Result<Vec<(i64, i64)>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let pairs: Vec<(i64, i64)> = db.prepare("SELECT a, b FROM artists_kept_apart ORDER BY a, b")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(pairs)
    }

    fn apart_kept_by(&self, change: i64) -> Result<bool> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        Ok(self.reader()?.query_row("SELECT EXISTS (SELECT 1 FROM artists_kept_apart WHERE change = ?1)", [change], |r| r.get(0))?)
    }

    fn keep_made_apart(&self, tx: &CatalogueTx, made: i64, change: i64, at: i64) -> Result<usize> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let artists: Vec<(i64, String)> = tx
            .prepare("SELECT a.id, a.name FROM artists a WHERE a.merged_into IS NULL AND NOT EXISTS (SELECT 1 FROM forgotten g WHERE g.subject = 'ar-' || a.id)")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let Some(key) = artists.iter().find(|(id, _)| *id == made).map(|(_, n)| cratarr_domain::identity::alike_key(n)) else { return Ok(0) };
        if key.is_empty() {
            return Ok(0);
        }
        let mut new = 0;
        for (id, name) in &artists {
            if *id != made && cratarr_domain::identity::alike_key(name) == key {
                new += self.keep_apart(tx, &[ArtistId::from_raw(made), ArtistId::from_raw(*id)], change, at)?;
            }
        }
        Ok(new)
    }

    fn unkeep_apart(&self, tx: &CatalogueTx, change: i64) -> Result<usize> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        Ok(tx.execute("DELETE FROM artists_kept_apart WHERE change = ?1", [change])?)
    }

    fn join_kept(&self, change: i64) -> Result<Option<String>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        Ok(self.reader()?.query_row("SELECT data FROM artist_joins WHERE change = ?1", [change], |r| r.get(0)).optional()?)
    }

    fn forget_join(&self, tx: &CatalogueTx, change: i64) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute("DELETE FROM artist_joins WHERE change = ?1", [change])?;
        Ok(())
    }

    fn merged_artists(&self) -> Result<HashMap<i64, i64>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<HashMap<i64, i64>> {
            let direct: HashMap<i64, i64> = db.prepare("SELECT id, merged_into FROM artists WHERE merged_into IS NOT NULL")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
            Ok(direct
                .keys()
                .map(|&a| {
                    let (mut at, mut hops) = (a, 0);
                    while let Some(&next) = direct.get(&at) {
                        at = next;
                        hops += 1;
                        if hops > direct.len() {
                            break;
                        }
                    }
                    (a, at)
                })
                .collect())
        };
        read(&*self.reader()?)
    }
}

impl CatalogueArtistLists for Catalogue {
    fn keep_artist_rows(&self, tx: &CatalogueTx, artist: ArtistId, source: &str, list: &[records::Listing], whole: bool) -> Result<usize> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let at = now();
        let n = artist_rows::keep_rows_in(tx, artist, source, list, whole, at)?;
        tx.prepare_cached("INSERT INTO artist_list_reads (artist, source, at) VALUES (?1, ?2, ?3) ON CONFLICT (artist, source) DO UPDATE SET at = max(at, excluded.at)")?
            .execute(params![artist.number(), source, at])?;
        Ok(n)
    }

    fn list_found(&self, tx: &CatalogueTx, artist: ArtistId, known: &Ref, how: &str) -> Result<Option<i64>> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let by_reference = crate::discography_catalogue::records::subjects_in(tx, known)?.iter().filter_map(|s| ids::artist_number(s)).find(|h| *h != artist.number());
        let by_list: Option<i64> = tx
            .prepare_cached("SELECT artist FROM artist_list_ids WHERE source = ?1 AND kind = ?2 AND value = ?3 AND artist <> ?4 ORDER BY at LIMIT 1")?
            .query_row(params![known.source, known.kind, known.value, artist.number()], |r| r.get(0))
            .optional()?;
        if let Some(holder) = by_reference.or(by_list) {
            return Ok(Some(holder));
        }
        tx.prepare_cached(
            "INSERT INTO artist_list_ids (artist, source, kind, value, how, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (artist, source, kind, value) DO UPDATE SET how = excluded.how, at = excluded.at",
        )?
        .execute(params![artist.number(), known.source, known.kind, known.value, how, now()])?;
        Ok(None)
    }

    fn credit_listed(&self, tx: &CatalogueTx, record: i64, artist: ArtistId) -> Result<bool> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let Some(record) = crate::records::merged_end(tx, record)? else { return Ok(false) };
        let credited = tx
            .prepare_cached("INSERT INTO record_artists (record, artist, position, how) SELECT ?1, ?2, 0, 'listing' WHERE NOT EXISTS (SELECT 1 FROM record_artists WHERE record = ?1)")?
            .execute(params![record, artist.number()])?
            > 0;
        if credited {
            crate::records::mains_changed(tx, record)?;
        }
        Ok(credited)
    }

    fn missing_of(&self, artist: ArtistId) -> Result<Vec<records::Requested>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<Vec<records::Requested>> {
            let records: Vec<i64> = db
                .prepare_cached(
                    "SELECT DISTINCT a.record FROM record_artists a JOIN records r ON r.id = a.record
                     WHERE a.artist = ?1 AND r.merged_into IS NULL AND (r.kind IS NULL OR r.kind IN ('album', 'ep')) ORDER BY a.record",
                )?
                .query_map([artist.number()], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let mut names = None;
            records::once_each(db, records::read_records_in(db, &records, &mut names)?.into_iter().filter(|q| q.holder.is_none()).collect())
        };
        read(&*self.reader()?)
    }

    fn missing_everywhere(&self) -> Result<(Vec<(i64, crate::discography_catalogue::artist_rows::NotHad)>, usize)> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        #[cfg(any(test, feature = "test-utils"))]
        {
            self.missing_makings().fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let hold = self.missing_hold().lock().unwrap_or_else(|p| p.into_inner()).take();
            if let Some(hold) = hold {
                let _ = hold.recv();
            }
        }
        let read = |db: &Connection| -> Result<(Vec<(i64, crate::discography_catalogue::artist_rows::NotHad)>, usize)> {
            // The artists with albums here (one credited first on a live record that holds live tracks), but those with no list of
            // their own (`library_artists_in`, Z1).
            const HERE: &str = records::LIBRARY_ARTISTS;
            let here = records::library_artists_in(db)?;
            let rows: Vec<(i64, i64)> = db
                .prepare_cached(&format!(
                    "SELECT a.artist, a.record FROM record_artists a JOIN records r ON r.id = a.record
                     WHERE a.position = 0 AND r.merged_into IS NULL AND (r.kind IS NULL OR r.kind IN ('album', 'ep'))
                       AND NOT EXISTS (SELECT 1 FROM tracks t WHERE t.record = r.id AND t.retired_at IS NULL AND (EXISTS (SELECT 1 FROM files f WHERE f.track = t.id AND f.folder >= 0 AND f.gone_at IS NULL AND f.trashed IS NULL) OR NOT EXISTS (SELECT 1 FROM files f WHERE f.track = t.id)))
                       AND a.artist IN ({HERE})
                     ORDER BY a.artist, a.record"
                ))?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let rows: Vec<(i64, i64)> = rows.into_iter().filter(|(artist, _)| here.binary_search(artist).is_ok()).collect();
            let read_lists: i64 = if here.is_empty() {
                0
            } else {
                let sql = format!("SELECT count(DISTINCT artist) FROM artist_list_reads WHERE artist IN ({})", records::id_list(&here));
                db.query_row(&sql, [], |r| r.get(0))?
            };
            let records: Vec<i64> = rows.iter().map(|(_, record)| *record).collect();
            let mut names = None;
            let mut read: std::collections::HashMap<i64, records::Requested> = records::read_records_in(db, &records, &mut names)?.into_iter().filter(|q| q.holder.is_none()).map(|q| (q.row.id, q)).collect();
            let mut by_artist: std::collections::BTreeMap<i64, Vec<records::Requested>> = std::collections::BTreeMap::new();
            for (artist, record) in rows {
                if let Some(q) = read.remove(&record) {
                    by_artist.entry(artist).or_default().push(q);
                }
            }
            // ENT.14 (e): and the artists' list rows no record holds, one album one row with their records (`artist_rows::not_had_in`).
            let listed: Vec<i64> = db.prepare_cached("SELECT DISTINCT artist FROM artist_rows ORDER BY artist")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            for artist in listed.into_iter().filter(|a| here.binary_search(a).is_ok()) {
                by_artist.entry(artist).or_default();
            }
            let mut out = Vec::new();
            for (artist, rows) in by_artist {
                let records = records::once_each(db, rows)?;
                out.extend(crate::discography_catalogue::artist_rows::not_had_in(db, ArtistId::from_raw(artist), records, &mut names)?.into_iter().map(|q| (artist, q)));
            }
            Ok((out, read_lists as usize))
        };
        read(&*self.reader()?)
    }

    fn keep_listing(&self, tx: &CatalogueTx, artist: Option<ArtistId>, list: &[records::Listing], how: &str) -> Result<Vec<i64>> {
        let at = now();
        let kept = records::keep_listing_in(tx, artist, list, how, at, Some(at))?;
        Ok(kept)
    }

    fn discogs_own(&self, tx: &CatalogueTx, artist: ArtistId, rows: Vec<records::Listing>, at: i64, protected: Option<&std::collections::BTreeSet<i64>>) -> Result<Vec<records::Listing>> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let mut kept = Vec::with_capacity(rows.len());
        for mut row in rows {
            let found = records::found_by_reference(tx, &row)?;
            let others = match found {
                Some(r) => had(tx, r)? || records::refs_in(tx, &ids::record(r))?.iter().any(|(s, ..)| s != "discogs"),
                None => false,
            };
            if others {
                kept.push(row);
                continue;
            }
            let master = row.refs.iter().find(|r| r.source == "discogs" && r.kind == "master").and_then(|r| r.value.parse::<i64>().ok());
            let own = match master {
                Some(m) => match tx.prepare_cached("SELECT kind FROM discogs_master_types WHERE master = ?1")?.query_row([m], |r| r.get::<_, Option<String>>(0)).optional()? {
                    Some(kind) => {
                        row.kind = kind.clone();
                        kind.is_some()
                    }
                    None if row.kind.is_some() => true,
                    None => {
                        tx.prepare_cached(
                            "INSERT INTO artist_master_rows (artist, master, title, year, cover, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                                 ON CONFLICT (artist, master) DO UPDATE SET title = excluded.title, year = excluded.year, cover = excluded.cover, at = excluded.at",
                        )?
                        .execute(params![artist.number(), m, row.title, row.year, row.cover, at])?;
                        false
                    }
                },
                None => row.kind.is_some(),
            };
            if own {
                kept.push(row);
            } else if let Some(record) = found
                && protected.is_some_and(|kept| !kept.contains(&record))
                && !tx.prepare_cached("SELECT 1 FROM \"references\" WHERE subject = ?1 AND how = 'hand'")?.exists([ids::record(record)])?
                && !tx.prepare_cached("SELECT 1 FROM records WHERE merged_into = ?1")?.exists([record])?
            {
                let gone = tx.prepare_cached("DELETE FROM record_artists WHERE record = ?1 AND artist = ?2 AND how = 'listing'")?.execute(params![record, artist.number()])?;
                if gone > 0 {
                    crate::records::mains_changed(tx, record)?;
                }
                if gone > 0 && !tx.prepare_cached("SELECT 1 FROM record_artists WHERE artist = ?1")?.exists([artist.number()])? {
                    tx.prepare_cached(records::LAST_CREDIT_WENT)?.execute(params![artist.number(), at])?;
                }
            }
        }
        Ok(kept)
    }

    fn masters_to_type(&self, since: i64, most: usize) -> Result<Vec<u64>> {
        read_as_records(self, |db| {
            let mut st = db.prepare_cached(
                "SELECT DISTINCT r.master FROM artist_master_rows r WHERE NOT EXISTS (SELECT 1 FROM discogs_master_types t WHERE t.master = r.master)
               AND (r.tried IS NULL OR r.tried < ?1) ORDER BY r.at DESC, r.master LIMIT ?2",
            )?;
            let rows = st.query_map(params![since, most as i64], |r| r.get::<_, i64>(0))?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().map(|m| m as u64).collect())
        })
    }

    fn master_untyped(&self, master: u64, since: i64) -> Result<bool> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        Ok(db
            .prepare_cached(
                "SELECT 1 FROM artist_master_rows r WHERE r.master = ?1 AND NOT EXISTS (SELECT 1 FROM discogs_master_types t WHERE t.master = r.master)
                   AND (r.tried IS NULL OR r.tried < ?2)",
            )?
            .exists(params![master as i64, since])?)
    }

    fn master_typed(&self, tx: &CatalogueTx, master: u64, said: Option<Option<String>>, at: i64) -> Result<()> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let Some(kind) = said else {
            tx.execute("UPDATE artist_master_rows SET tried = ?2 WHERE master = ?1", params![master as i64, at])?;
            return Ok(());
        };
        tx.execute("INSERT OR REPLACE INTO discogs_master_types (master, kind, at) VALUES (?1, ?2, ?3)", params![master as i64, kind, at])?;
        let rows: Vec<(i64, String, Option<i32>, Option<String>)> = tx
            .prepare("SELECT artist, title, year, cover FROM artist_master_rows WHERE master = ?1")?
            .query_map([master as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        tx.execute("DELETE FROM artist_master_rows WHERE master = ?1", [master as i64])?;
        if kind.is_some() {
            for (artist, title, year, cover) in rows {
                let name: Option<String> = tx.query_row("SELECT name FROM artists WHERE id = ?1", [artist], |r| r.get(0)).optional()?;
                let Some(name) = name else { continue };
                let row = records::Listing { title, artist: name, year, kind: kind.clone(), cover, refs: vec![cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", &master.to_string())], ..records::Listing::default() };
                // ENT.14 (e): a row of theirs, never a record.
                crate::discography_catalogue::artist_rows::keep_row_in(tx, ArtistId::from_raw(artist), "discogs", &row, at)?;
            }
        }
        Ok(())
    }

    fn bandcamp_only_seen(&self, tx: &CatalogueTx, artist: ArtistId, at: i64) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute(
            "UPDATE records SET seen_at = max(COALESCE(seen_at, 0), ?2)
             WHERE id IN (SELECT record FROM record_artists WHERE artist = ?1)
               AND NOT EXISTS (SELECT 1 FROM \"references\" f WHERE f.subject = 'al-' || records.id AND f.source <> 'bandcamp')",
            params![artist.number(), at],
        )?;
        Ok(())
    }

    fn rereads_due(&self, now: i64) -> Result<Vec<(i64, Vec<&'static str>)>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<Vec<(i64, Vec<&'static str>)>> {
            let artists = records::library_artists_in(db)?;
            // Its list there read last (`artist_list_reads`, ENT.14 (e)), else the re-read's last coming to it, 0 for neither. (`?1`: its
            // subject, unused.)
            let mut last = db.prepare_cached(
                "SELECT max(COALESCE((SELECT at FROM artist_list_reads WHERE artist = ?3 AND source = ?2), 0),
                            COALESCE((SELECT at FROM list_reread WHERE artist = ?3 AND source = ?2), 0))",
            )?;
            let mut due: Vec<(i64, i64, Vec<&'static str>)> = Vec::new();
            for &artist in &artists {
                let (mut oldest, mut sources) = (i64::MAX, Vec::new());
                for source in records::REREAD_SOURCES {
                    let at: i64 = last.query_row(params![ids::artist(artist), source, artist], |r| r.get(0))?;
                    if at < now - records::REREAD_EVERY {
                        oldest = oldest.min(at);
                        sources.push(source);
                    }
                }
                if !sources.is_empty() {
                    due.push((oldest, artist, sources));
                }
            }
            due.sort_by_key(|(oldest, artist, _)| (*oldest, *artist));
            due.truncate(artists.len().div_ceil(records::REREAD_DAYS));
            Ok(due.into_iter().map(|(_, artist, sources)| (artist, sources)).collect())
        };
        read(&*self.reader()?)
    }

    fn reread_tried(&self, tx: &CatalogueTx, artist: ArtistId, source: &str, at: i64) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute(
            "INSERT INTO list_reread (artist, source, at) VALUES (?1, ?2, ?3) ON CONFLICT (artist, source) DO UPDATE SET at = max(at, excluded.at)",
            params![artist.number(), source, at],
        )?;
        Ok(())
    }

    fn artist_records_seen(&self, tx: &CatalogueTx, artist: ArtistId, at: i64) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        // SE1: the records and the artist row seen together, in one transaction.
        tx.execute(
            "UPDATE records SET seen_at = max(COALESCE(seen_at, 0), ?2)
                 WHERE id IN (SELECT record FROM record_artists WHERE artist = ?1) AND NOT EXISTS (SELECT 1 FROM tracks t WHERE t.record = records.id)",
            params![artist.number(), at],
        )?;
        tx.execute("UPDATE artist_rows SET at = max(at, ?2) WHERE artist = ?1", params![artist.number(), at])?;
        Ok(())
    }
}

impl CatalogueCredits for Catalogue {
    fn artist_records(&self, artist: ArtistId, off: &[i64]) -> Result<(usize, usize)> {
        let off = serde_json::to_string(off)?;
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<(usize, usize)> {
            let (own, listed): (i64, i64) = db.prepare_cached(
                "SELECT count(CASE WHEN EXISTS (SELECT 1 FROM tracks t WHERE t.record = r.id AND t.retired_at IS NULL
                          AND (NOT EXISTS (SELECT 1 FROM files f WHERE f.track = t.id)
                               OR EXISTS (SELECT 1 FROM files f WHERE f.track = t.id AND f.folder NOT IN (SELECT value FROM json_each(?2))))) THEN 1 END),
                        count(CASE WHEN ra.how = 'listing' AND NOT EXISTS (SELECT 1 FROM tracks t WHERE t.record = r.id AND t.retired_at IS NULL) THEN 1 END)
                 FROM record_artists ra JOIN records r ON r.id = ra.record WHERE ra.artist = ?1 AND r.merged_into IS NULL AND r.retired_at IS NULL",
            )?
            .query_row(params![artist.number(), off], |r| Ok((r.get(0)?, r.get(1)?)))?;
            let rows: i64 = db.prepare_cached("SELECT count(*) FROM artist_rows WHERE artist = ?1")?.query_row([artist.number()], |r| r.get(0))?;
            Ok((usize::try_from(own).unwrap_or(0), usize::try_from(listed + rows).unwrap_or(0)))
        };
        read(&*self.reader()?)
    }

    fn records_crediting(&self, artist: ArtistId) -> Result<Vec<i64>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT DISTINCT ra.record FROM record_artists ra JOIN records r ON r.id = ra.record WHERE ra.artist = ?1 AND r.merged_into IS NULL")?;
        Ok(st.query_map([artist.number()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    fn join_backing(&self) -> Result<(std::collections::BTreeSet<String>, std::collections::BTreeSet<String>)> {
        credits::join_backing_in(&*self.reader()?)
    }

    fn credits_kept(&self, record: i64) -> Result<Vec<Kept>> {
        credits::credits_in(&*self.reader()?, record)
    }

    fn credits_read(&self, record: i64, library: &dyn Fn(i64) -> cratarr_rules::holding::Library) -> Result<cratarr_domain::credits::Credits> {
        let rules = self.folder_rules();
        let read = |c: &mut Connection| -> Result<cratarr_domain::credits::Credits> {
            let tx = c.transaction()?;
            let end = crate::records::merged_end(&tx, record)?.unwrap_or(record);
            // SCENARIOS-JA's backings, in the same read.
            let rules = rules.clone().with_backed(credits::join_backing_in(&tx)?);
            let out = credits::credits_read_in(&tx, end, library, &rules)?;
            tx.commit()?;
            Ok(out)
        };
        read(&mut *self.reader()?)
    }

    fn credited(&self, source: &str, person: &str) -> Result<bool> {
        credits::credited_in(&*self.reader()?, source, person)
    }

    fn record_credits_named(&self, record: i64) -> Result<Vec<(i64, String)>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<Vec<(i64, String)>> {
            let mut st = db.prepare_cached("SELECT a.id, a.name FROM record_artists r JOIN artists a ON a.id = r.artist WHERE r.record = ?1 ORDER BY r.position, a.id")?;
            let rows = st.query_map([record], |r| Ok((r.get(0)?, r.get(1)?)))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        };
        read(&*self.reader()?)
    }

    fn record_artists(&self, record: i64) -> Result<Vec<i64>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT artist FROM record_artists WHERE record = ?1 ORDER BY position")?;
        let rows = st.query_map([record], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn credit_opened(&self, tx: &CatalogueTx, record: i64, artist: Option<&cratarr_catalogue::catalogue::identity::Ref>, name: &str, by_name: bool) -> Result<Option<i64>> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let Some(record) = crate::records::merged_end(tx, record)? else { return Ok(None) };
        if tx.prepare_cached("SELECT 1 FROM record_artists WHERE record = ?1")?.exists([record])? || name.trim().is_empty() {
            return Ok(None);
        }
        let credited = match artist {
            Some(r) => Some(crate::discography_catalogue::artists::by_reference_in(tx, r, name.trim(), "link", true, now())?),
            None if by_name => one_live_artist_in(tx, name)?,
            None => None,
        };
        if let Some(artist) = credited
            && tx.prepare_cached("INSERT OR IGNORE INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'listing')")?.execute(params![record, artist])? > 0
        {
            crate::records::mains_changed(tx, record)?;
        }
        Ok(credited)
    }
}

impl CatalogueHandCredits for Catalogue {
    fn record_mains(&self, record: i64) -> Result<Vec<crate::credit_hand::MainNow>> {
        credit_hand::record_mains(&*self.reader()?, record)
    }

    fn hand_credit(&self, record: i64) -> Result<Option<crate::credit_hand::HandCredit>> {
        crate::credit_hand::hand_in(&*self.reader()?, record)
    }

    fn set_hand_credit(&self, tx: &CatalogueTx, record: i64, mains: &[crate::credit_hand::HandMain], change: Option<i64>, at: i64) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        credit_hand::write_hand_in(tx, record, mains, change, at)?;
        // The library builds the record's credit anew (its tracks as the record).
        self.told_after_commit(tx);
        Ok(())
    }

    fn reset_hand_credit(&self, tx: &CatalogueTx, record: i64, at: i64) -> Result<bool> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let held = credit_hand::reset_in(tx, record, at)?;
        if held {
            self.told_after_commit(tx);
        }
        Ok(held)
    }

    fn offer_of(&self, artist: ArtistId, record: i64) -> Result<Vec<i64>> {
        credit_hand::offer_of(&*self.reader()?, artist, record)
    }

    fn artist_by_hand(&self, tx: &CatalogueTx, name: &str, at: i64) -> Result<i64> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        crate::artists::give_artist(tx, name.trim(), at)
    }

    fn forget_made_artist(&self, tx: &CatalogueTx, artist: ArtistId, kept: &BTreeSet<i64>, now: i64) -> Result<bool> {
        if kept.contains(&artist.number()) {
            return Ok(false);
        }
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let bare = credit_hand::made_artist_bare(tx, artist)?;
        if bare {
            crate::discography_catalogue::records::forget_artists_in(tx, &[artist.number()], now)?;
        }
        Ok(bare)
    }

    fn keep_hand_change(&self, tx: &CatalogueTx, change: i64, data: &str) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        credit_hand::keep_hand_change(tx, change, data)
    }

    fn hand_change_kept(&self, change: i64) -> Result<Option<String>> {
        credit_hand::hand_change_kept(&*self.reader()?, change)
    }

    fn forget_hand_change(&self, tx: &CatalogueTx, change: i64) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        credit_hand::forget_hand_change(tx, change)
    }

    fn pick_context(&self, artist: ArtistId) -> Result<(Vec<(i64, String)>, Vec<(String, String)>)> {
        credit_hand::pick_context(&*self.reader()?, artist)
    }

    fn picker_of(&self, artist: ArtistId, q: &str, most: usize) -> Result<Vec<(i64, String, &'static str)>> {
        credit_hand::picker_of(&*self.reader()?, artist, q, most)
    }
}

impl CatalogueOwed for Catalogue {
    fn owed_artists(&self, most: usize) -> Result<Vec<(i64, i64, bool)>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<Vec<(i64, i64, bool)>> {
            let mut st = db.prepare_cached("SELECT o.n, o.artist, EXISTS (SELECT 1 FROM artists a WHERE a.id = o.artist) FROM artist_owed o ORDER BY o.n LIMIT ?1")?;
            let rows = st.query_map([i64::try_from(most).unwrap_or(i64::MAX)], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        };
        // On the writer: a command's own write is read back before its answer (CP9).
        read(&*self.reader()?)
    }

    fn owe_artists(&self, tx: &CatalogueTx, artists: &[ArtistId]) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        for artist in artists {
            tx.execute("DELETE FROM artist_owed WHERE artist = ?1", [artist.number()])?;
            tx.execute("INSERT INTO artist_owed (artist) VALUES (?1)", [artist.number()])?;
        }
        Ok(())
    }

    fn owed_artists_of(&self, artists: &[ArtistId]) -> Result<Vec<(i64, i64, bool)>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT o.n, o.artist, EXISTS (SELECT 1 FROM artists a WHERE a.id = o.artist) FROM artist_owed o WHERE o.artist = ?1")?;
        let mut owed = Vec::new();
        for artist in artists {
            owed.extend(st.query_map([artist.number()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?);
        }
        Ok(owed)
    }

    fn owed_artists_moved(&self, tx: &CatalogueTx, moved: &[(i64, i64, bool)]) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        {
            let mut st = tx.prepare_cached("DELETE FROM artist_owed WHERE n = ?1 AND artist = ?2")?;
            for (n, artist, _) in moved {
                st.execute(params![n, artist])?;
            }
        }
        Ok(())
    }

    fn owed_labels(&self, most: usize) -> Result<Vec<(i64, i64, bool)>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT o.n, o.label, EXISTS (SELECT 1 FROM labels l WHERE l.id = o.label) FROM label_owed o ORDER BY o.n LIMIT ?1")?;
        let rows = st.query_map([i64::try_from(most).unwrap_or(i64::MAX)], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn owe_labels(&self, tx: &CatalogueTx, labels: &[i64]) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        for label in labels {
            tx.execute("DELETE FROM label_owed WHERE label = ?1", [label])?;
            tx.execute("INSERT INTO label_owed (label) VALUES (?1)", [label])?;
        }
        Ok(())
    }

    fn owed_labels_of(&self, labels: &[i64]) -> Result<Vec<(i64, i64, bool)>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT o.n, o.label, EXISTS (SELECT 1 FROM labels l WHERE l.id = o.label) FROM label_owed o WHERE o.label = ?1")?;
        let mut owed = Vec::new();
        for label in labels {
            owed.extend(st.query_map([label], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?);
        }
        Ok(owed)
    }

    fn owed_labels_moved(&self, tx: &CatalogueTx, moved: &[(i64, i64, bool)]) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        {
            let mut st = tx.prepare_cached("DELETE FROM label_owed WHERE n = ?1 AND label = ?2")?;
            for (n, label, _) in moved {
                st.execute(params![n, label])?;
            }
        }
        Ok(())
    }

    fn owe_records(&self, tx: &CatalogueTx, records: &[i64]) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        crate::record_log::owe(tx, records)
    }

    fn owed_records(&self, most: usize) -> Result<Vec<crate::record_log::Owed>> {
        crate::record_log::rows(&*self.reader()?, most, None)
    }

    fn owed_records_of(&self, records: &[i64]) -> Result<Vec<crate::record_log::Owed>> {
        crate::record_log::rows(&*self.reader()?, usize::MAX, Some(records))
    }

    fn owed_moved(&self, tx: &CatalogueTx, moved: &[crate::record_log::Owed]) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        crate::record_log::moved(tx, moved)
    }
}

impl CatalogueCovers for Catalogue {
    fn kept_cover(&self, record: i64) -> Result<Option<covers::Cover>> {
        let db = self.reader()?;
        let Some(end) = crate::records::merged_end(&db, record)? else { return Ok(None) };
        covers::read(&db, end)
    }

    fn keep_cover(&self, tx: &CatalogueTx, record: i64, cover: &covers::Cover) -> Result<Option<covers::Cover>> {
        let end = crate::records::merged_end(tx, record)?.unwrap_or(record);
        covers::keep_in(tx, end, cover)
    }

    fn drop_cover(&self, tx: &CatalogueTx, record: i64) -> Result<Option<covers::Cover>> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let end = crate::records::merged_end(tx, record)?.unwrap_or(record);
        let before = covers::read(tx, end)?;
        tx.execute("DELETE FROM record_covers WHERE record = ?1", [end])?;
        Ok(before)
    }

    fn drop_covers_of_run(&self, tx: &CatalogueTx, run: i64) -> Result<Vec<i64>> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        // SE1: the run's picks dropped and what they were, in one transaction.
        let records: Vec<i64> = tx.prepare("DELETE FROM record_covers WHERE run = ?1 AND how = ?2 RETURNING record")?.query_map(params![run, covers::CARRIED], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(records)
    }

    fn candidate_cover(&self, record: i64, source: &str, at: i64) -> Result<Option<covers::Cover>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let end = crate::records::merged_end(&db, record)?.unwrap_or(record);
        Ok(db
            .prepare_cached("SELECT bytes, mime, source, who, at, how FROM cover_candidates WHERE record = ?1 AND source = ?2 AND at = ?3")?
            .query_row(params![end, source, at], |r| {
                Ok(covers::Cover { bytes: r.get(0)?, mime: r.get(1)?, source: r.get(2)?, who: r.get::<_, Option<String>>(3)?.map(AccountId::from_raw), at: r.get(4)?, how: r.get(5)?, run: None, change: None })
            })
            .optional()?)
    }

    fn cover_candidates(&self, record: i64) -> Result<Vec<(String, i64)>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let end = crate::records::merged_end(&db, record)?.unwrap_or(record);
        let rows = db.prepare("SELECT source, at FROM cover_candidates WHERE record = ?1 ORDER BY at DESC")?.query_map([end], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }
}

impl CatalogueBandcampPages for Catalogue {
    fn keep_bandcamp_credit(&self, tx: &CatalogueTx, page: &str, credit: &str, outcome: &str, at: i64) -> Result<()> {
        let Some(page) = crate::discography_catalogue::bandcamp_pages::key(page) else { return Ok(()) };
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.prepare_cached(
            "INSERT INTO bandcamp_credits (page, credit, outcome, at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (page) DO UPDATE SET credit = excluded.credit, outcome = excluded.outcome, at = excluded.at",
        )?
        .execute(params![page, credit, outcome, at])?;
        Ok(())
    }

    fn bandcamp_credit(&self, page: &str) -> Result<Option<bandcamp_credits::KeptCredit>> {
        let Some(page) = crate::discography_catalogue::bandcamp_pages::key(page) else { return Ok(None) };
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut kept = db.prepare_cached("SELECT credit, outcome, at FROM bandcamp_credits WHERE page = ?1")?;
        Ok(kept.query_row([&page], |r| Ok(bandcamp_credits::KeptCredit { credit: r.get(0)?, outcome: r.get(1)?, at: r.get(2)? })).optional()?)
    }

    fn bandcamp_credits_holding(&self, text: &str) -> Result<Vec<(String, bandcamp_credits::KeptCredit)>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT page, credit, outcome, at FROM bandcamp_credits WHERE instr(outcome, ?1) > 0")?;
        let rows = st.query_map([text], |r| Ok((r.get(0)?, bandcamp_credits::KeptCredit { credit: r.get(1)?, outcome: r.get(2)?, at: r.get(3)? })))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn keep_bandcamp_page(&self, tx: &CatalogueTx, page: &str, streamable: usize, at: i64) -> Result<()> {
        let Some(page) = bandcamp_pages::key(page) else { return Ok(()) };
        let n = i64::try_from(streamable)?;
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.prepare_cached(
            "INSERT INTO bandcamp_pages (page, streamable, at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (page) DO UPDATE SET streamable = excluded.streamable, at = excluded.at",
        )?
        .execute(params![page, n, at])?;
        Ok(())
    }

    fn silent_bandcamp_pages<'a>(&self, pages: impl IntoIterator<Item = &'a str>) -> Result<HashSet<String>> {
        let keyed: Vec<(String, String)> = pages.into_iter().filter_map(|p| Some((p.to_string(), bandcamp_pages::key(p)?))).collect();
        if keyed.is_empty() {
            return Ok(HashSet::new());
        }
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut silent = db.prepare_cached("SELECT EXISTS (SELECT 1 FROM bandcamp_pages WHERE page = ?1 AND streamable = 0)")?;
        let mut out = HashSet::new();
        for (asked, page) in keyed {
            if silent.query_row([&page], |r| r.get::<_, bool>(0))? {
                out.insert(asked);
            }
        }
        Ok(out)
    }
}

impl CatalogueLabels for Catalogue {
    fn labels_by_record(&self) -> Result<HashMap<i64, Vec<i64>>> {
        label_join::by_record(&*self.reader()?)
    }

    fn records_of_labels(&self, labels: &[i64]) -> Result<Vec<i64>> {
        if labels.is_empty() {
            return Ok(Vec::new());
        }
        label_join::records_of(&*self.reader()?, labels)
    }

    fn labels_of_key(&self, name: &str) -> Result<Vec<i64>> {
        label_join::of_key(&*self.reader()?, name)
    }

    fn label_for(&self, tx: &CatalogueTx, name: &str) -> Result<i64> {
        let key = labels::key(name);
        // SE1: found or made, the label with its number, in one transaction.
        match labels::label_by_key(tx, &key)? {
            Some(id) => Ok(id),
            None => labels::give_label(tx, &key, name, now()),
        }
    }

    fn labels_of_word(&self, word: &str) -> Result<Vec<i64>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT id FROM labels WHERE key = ?1 AND merged_into IS NULL ORDER BY id")?;
        Ok(st.query_map([labels::key(word.trim())], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    fn label(&self, id: i64) -> Result<Option<labels::LabelRow>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        Ok(self.reader()?.prepare_cached("SELECT id, name FROM labels WHERE id = ?1")?.query_row([id], |r| Ok(labels::LabelRow { id: r.get(0)?, name: r.get(1)? })).optional()?)
    }

    fn label_records(&self, label: i64) -> Result<Vec<(i64, String)>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT record, catno FROM record_labels WHERE label = ?1 ORDER BY record, catno")?;
        let rows = st.query_map([label], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn record_labels(&self, record: i64) -> Result<Vec<(labels::LabelRow, String)>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<Vec<(labels::LabelRow, String)>> {
            let mut st = db.prepare_cached("SELECT l.id, l.name, r.catno FROM record_labels r JOIN labels l ON l.id = r.label WHERE r.record = ?1 ORDER BY l.id, r.catno")?;
            let rows = st.query_map([record], |r| Ok((labels::LabelRow { id: r.get(0)?, name: r.get(1)? }, r.get(2)?)))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        };
        read(&*self.reader()?)
    }

    fn label_kept(&self, label: i64) -> Result<Option<labels::LabelKept>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<Option<labels::LabelKept>> {
            let Some(row) = db.prepare_cached("SELECT id, name FROM labels WHERE id = ?1")?.query_row([label], |r| Ok(labels::LabelRow { id: r.get(0)?, name: r.get(1)? })).optional()? else {
                return Ok(None);
            };
            let ties: Vec<(i64, String)> =
                db.prepare_cached("SELECT record, catno FROM record_labels WHERE label = ?1 ORDER BY record, catno")?.query_map([label], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
            let mut tied = Vec::with_capacity(ties.len());
            for (record, catno) in ties {
                if let Some(end) = crate::records::merged_end(db, record)? {
                    tied.push((end, catno));
                }
            }
            let listed: Vec<labels::LabelListed> = db
                .prepare_cached(&format!("SELECT {ROW_COLUMNS} FROM label_rows WHERE label = ?1 ORDER BY source, at, ref_kind, ref_value"))?
                .query_map([label], labels::listed_of)?
                .collect::<rusqlite::Result<_>>()?;
            // F11.2: a row no record holds that a record the house has of its artist and title is one album with is that record's row, as
            // an open of it joins it (`records::had_by_names_in`): never shown beside it. RG5: the list's rows judged together (X8).
            let mut named = None;
            let joined: Vec<Option<i64>> = {
                let asked: Vec<(&[Ref], &str, &str, Option<&str>)> =
                    listed.iter().map(|l| (std::slice::from_ref(&l.reference), l.artist.as_str(), l.title.as_str(), l.kind.as_deref())).collect();
                crate::discography_catalogue::records::had_by_names_in(db, &asked, 0, &mut named)?.into_iter().map(|j| j.map(|(had, _)| had)).collect()
            };
            let mut rows = Vec::with_capacity(listed.len());
            for (l, by_names) in listed.into_iter().zip(joined) {
                let found = match crate::discography_catalogue::records::found_by_reference(db, &records::Listing { refs: vec![l.reference.clone()], ..Default::default() })? {
                    Some(found) => Some(found),
                    None => by_names,
                };
                rows.push((l, found));
            }
            let wanted: Vec<i64> = tied.iter().map(|(r, _)| *r).chain(rows.iter().filter_map(|(_, r)| *r)).collect::<BTreeSet<_>>().into_iter().collect();
            let mut names = None;
            let records: HashMap<i64, records::Requested> = crate::discography_catalogue::records::read_records_in(db, &wanted, &mut names)?.into_iter().map(|q| (q.row.id, q)).collect();
            let reads: HashMap<String, labels::LabelRead> = db
                .prepare_cached("SELECT source, at, next FROM label_reads WHERE label = ?1")?
                .query_map([label], |r| Ok((r.get::<_, String>(0)?, labels::LabelRead { at: r.get(1)?, next: r.get(2)? })))?
                .collect::<rusqlite::Result<_>>()?;
            let refs: Vec<Ref> = db
                .prepare_cached("SELECT source, kind, value FROM \"references\" WHERE subject = ?1 ORDER BY source, kind, value")?
                .query_map([ids::label(label)], |r| Ok(Ref { source: r.get(0)?, kind: r.get(1)?, value: r.get(2)? }))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(Some(labels::LabelKept { label: row, tied, rows, records, reads, refs }))
        };
        read(&*self.reader()?)
    }

    fn labels_shown(&self, asked: &[(Option<Ref>, String)]) -> Result<Vec<Option<i64>>> {
        let read = |db: &Connection| -> Result<Vec<Option<i64>>> {
            let mut out = Vec::with_capacity(asked.len());
            for (r, name) in asked {
                out.push(match r {
                    Some(r) => labels::holding_in(db, r)?,
                    None if name.trim().is_empty() => None,
                    None => labels::one_of_name_in(db, name)?,
                });
            }
            Ok(out)
        };
        read(&*self.reader()?)
    }

    fn open_label(&self, tx: &CatalogueTx, r: &Ref, name: &str, by_name: bool) -> Result<i64> {
        if let Some(id) = labels::holding_in(tx, r)? {
            return Ok(id);
        }
        let at = now();
        // A1.8.4: a namesake (`by_name` false) joins no label by its name.
        let joined = if by_name { labels::joined_by_name_in(tx, r, name)? } else { None };
        let id = match joined {
            Some(one) => one,
            None => labels::give_label(tx, &labels::key(name.trim()), name.trim(), at)?,
        };
        if !crate::discography_catalogue::records::put_reference(tx, &ids::label(id), r, "link", at, false)?.kept() {
            anyhow::bail!("Another holds {} {}.", r.source, r.value);
        }
        Ok(id)
    }

    fn keep_label_rows(&self, tx: &CatalogueTx, label: i64, source: &str, rows: &[labels::LabelListed], next: Option<i64>, first: bool, at: i64) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        {
            let mut put = tx.prepare_cached(
                "INSERT OR REPLACE INTO label_rows (label, source, ref_kind, ref_value, title, artist, year, catno, kind, cover, at, also)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            )?;
            for r in rows {
                put.execute(params![label, r.reference.source, r.reference.kind, r.reference.value, r.title, r.artist, r.year, r.catno, r.kind, r.cover, at, labels::also_text(&r.also)])?;
            }
        }
        if first {
            tx.prepare_cached("INSERT OR REPLACE INTO label_reads (label, source, at, next) VALUES (?1, ?2, ?3, ?4)")?.execute(params![label, source, at, next])?;
        } else if tx.prepare_cached("UPDATE label_reads SET next = ?3 WHERE label = ?1 AND source = ?2")?.execute(params![label, source, next])? == 0 {
            tx.prepare_cached("INSERT INTO label_reads (label, source, at, next) VALUES (?1, ?2, ?3, ?4)")?.execute(params![label, source, at, next])?;
        }
        Ok(())
    }

    fn label_row_of(&self, r: &Ref, label: Option<i64>) -> Result<Option<(i64, labels::LabelListed)>> {
        read_as_records(self, |db| {
            let mut st = db.prepare_cached(&format!(
                "SELECT label, {ROW_COLUMNS} FROM label_rows WHERE source = ?1 AND ref_kind = ?2 AND ref_value = ?3 ORDER BY label IS ?4 DESC, at DESC LIMIT 1"
            ))?;
            Ok(st
                .query_row(params![r.source, r.kind, r.value, label], |row| {
                    Ok((
                        row.get(0)?,
                        labels::LabelListed {
                            reference: Ref { source: row.get(1)?, kind: row.get(2)?, value: row.get(3)? },
                            title: row.get(4)?,
                            artist: row.get(5)?,
                            year: row.get(6)?,
                            catno: row.get(7)?,
                            kind: row.get(8)?,
                            cover: row.get(9)?,
                            also: labels::also_of(&row.get::<_, String>(10)?),
                        },
                    ))
                })
                .optional()?)
        })
    }

    fn tie_label(&self, tx: &CatalogueTx, record: i64, label: i64, catno: &str) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute(
            "INSERT OR IGNORE INTO record_labels (record, label, catno, how) SELECT ?1, ?2, ?3, 'listing'
             WHERE EXISTS (SELECT 1 FROM labels WHERE id = ?2) AND NOT EXISTS (SELECT 1 FROM record_labels WHERE record = ?1 AND label = ?2)",
            params![record, label, catno],
        )?;
        Ok(())
    }

    fn label_named(&self, id: i64) -> Result<Option<labels::NamedLabel>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<Option<labels::NamedLabel>> {
            Ok(db
                .prepare_cached(
                    "SELECT l.id, l.name, n.number, EXISTS (SELECT 1 FROM labels o WHERE o.key = l.key AND o.id <> l.id AND o.merged_into IS NULL)
                     FROM labels l LEFT JOIN label_numbers n ON n.label = l.id WHERE l.id = ?1",
                )?
                .query_row([id], |r| Ok(labels::NamedLabel { id: r.get(0)?, name: r.get(1)?, number: r.get(2)?, namesakes: r.get(3)? }))
                .optional()?)
        };
        read(&*self.reader()?)
    }

    fn label_shares_its_name(&self, label: i64) -> Result<bool> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        Ok(self.reader()?.prepare_cached("SELECT 1 FROM labels l JOIN labels o ON o.key = l.key AND o.id <> l.id AND o.merged_into IS NULL WHERE l.id = ?1")?.exists([label])?)
    }

    fn labels_in_set(&self, off: &[i64]) -> Result<Vec<labels::LabelInSet>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<Vec<labels::LabelInSet>> {
            let off = off.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
            let present = cratarr_store::catalogue::PRESENT_F;
            let sql = format!(
                "SELECT l.id, l.name, l.key, n.number,
                   (SELECT count(DISTINCT t.record) FROM record_labels t WHERE t.label = l.id),
                   (SELECT count(DISTINCT t.record) FROM record_labels t WHERE t.label = l.id AND (
                      NOT EXISTS (SELECT 1 FROM tracks k JOIN files f ON f.track = k.id WHERE k.record = t.record AND k.retired_at IS NULL AND {present})
                      OR EXISTS (SELECT 1 FROM tracks k JOIN files f ON f.track = k.id WHERE k.record = t.record AND k.retired_at IS NULL AND {present} AND f.folder NOT IN ({off}))))
                 FROM labels l LEFT JOIN label_numbers n ON n.label = l.id WHERE l.merged_into IS NULL ORDER BY l.id"
            );
            let mut st = db.prepare(&sql)?;
            let rows = st.query_map([], |r| {
                Ok(labels::LabelInSet {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    key: r.get(2)?,
                    number: r.get(3)?,
                    tied: usize::try_from(r.get::<_, i64>(4)?).unwrap_or(0),
                    in_set: usize::try_from(r.get::<_, i64>(5)?).unwrap_or(0),
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        };
        read(&*self.reader()?)
    }

    fn keep_label_said(&self, tx: &CatalogueTx, label: i64, r: &Ref, by: &AccountId) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute(
            "INSERT OR IGNORE INTO label_said (label, source, kind, value, by, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![label, r.source, r.kind, r.value, by.as_str(), now()],
        )?;
        Ok(())
    }

    fn label_said(&self, label: i64) -> Result<Vec<(Ref, String)>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT source, kind, value, by FROM label_said WHERE label = ?1 ORDER BY source, kind, value")?;
        let rows = st.query_map([label], |r| Ok((Ref { source: r.get(0)?, kind: r.get(1)?, value: r.get(2)? }, r.get(3)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn tie_read_labels(&self, tx: &CatalogueTx, record: i64, source: &str, labels: &[labels::ReadLabel]) -> Result<Vec<i64>> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        use cratarr_domain::label::{ReadNamed, Tie, tie};
        let Some(record) = crate::records::merged_end(tx, record)? else { return Ok(Vec::new()) };
        if cratarr_catalogue::catalogue_ext::records::had(tx, record)? {
            return Ok(Vec::new());
        }
        let at = now();
        let mut tied = Vec::new();
        for l in labels {
            let name = l.name.trim();
            let named = ReadNamed { name: name.to_string(), namesake: l.namesake, holder: labels::holding_in(tx, &l.reference)?, of_name: labels::labels_of_name_in(tx, name, &l.reference)? };
            let label = match tie(&named) {
                Tie::None => continue,
                Tie::Holder(id) => id,
                made_or_joined => {
                    let id = match made_or_joined {
                        Tie::Joins(one) => one,
                        _ => labels::give_label(tx, &labels::key(name), name, at)?,
                    };
                    if !crate::discography_catalogue::records::put_reference(tx, &ids::label(id), &l.reference, "link", at, false)?.kept() {
                        continue;
                    }
                    id
                }
            };
            tx.prepare_cached(
                "INSERT INTO record_labels (record, label, catno, how) VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT (record, label, catno) DO UPDATE SET how = record_labels.how || ',' || excluded.how
                     WHERE instr(',' || record_labels.how || ',', ',' || excluded.how || ',') = 0",
            )?
            .execute(params![record, label, l.catno.as_deref().map(str::trim).unwrap_or_default(), source])?;
            if !tied.contains(&label) {
                tied.push(label);
            }
        }
        Ok(tied)
    }
}

impl CatalogueLabelJoins for Catalogue {
    fn merged_labels(&self) -> Result<HashMap<i64, i64>> {
        label_join::merged(&*self.reader()?)
    }

    fn join_labels(&self, tx: &CatalogueTx, from: i64, into: i64) -> Result<Option<crate::label_join::LabelJoined>> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let Some(joined) = label_join::join(tx, from, into)? else {
            return Ok(None);
        };
        self.told_after_commit(tx);
        Ok(Some(joined))
    }

    fn unjoin_labels(&self, tx: &CatalogueTx, joined: &crate::label_join::LabelJoined) -> Result<bool> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        if !label_join::unjoin(tx, joined)? {
            return Ok(false);
        }
        self.told_after_commit(tx);
        Ok(true)
    }

    fn keep_label_join(&self, tx: &CatalogueTx, change: i64, data: &str) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        label_join::keep(tx, change, data)
    }

    fn label_join_kept(&self, change: i64) -> Result<Option<String>> {
        label_join::kept(&*self.reader()?, change)
    }

    fn forget_label_join(&self, tx: &CatalogueTx, change: i64) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        label_join::forget(tx, change)
    }
}

impl CatalogueReferences for Catalogue {
    fn held_releases(&self) -> Result<Vec<String>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare(
            "SELECT DISTINCT f.value FROM \"references\" f JOIN records r ON 'al-' || r.id = f.subject
             WHERE f.source = 'musicbrainz' AND f.kind = 'release' AND f.how <> 'files' AND r.merged_into IS NULL AND r.retired_at IS NULL
               AND EXISTS (SELECT 1 FROM tracks t JOIN files x ON x.track = t.id WHERE t.record = r.id AND t.retired_at IS NULL AND x.gone_at IS NULL)
             ORDER BY f.value",
        )?;
        let rows = st.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn release_held_by_had(&self, release: &str) -> Result<bool> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM \"references\" f JOIN records r ON 'al-' || r.id = f.subject
             WHERE f.source = 'musicbrainz' AND f.kind = 'release' AND f.value = ?1 AND f.how <> 'files' AND r.merged_into IS NULL AND r.retired_at IS NULL
               AND EXISTS (SELECT 1 FROM tracks t JOIN files x ON x.track = t.id WHERE t.record = r.id AND t.retired_at IS NULL AND x.gone_at IS NULL))",
        )?;
        Ok(st.query_row([release], |r| r.get(0))?)
    }

    fn confirm_paired(&self, over: holding::ConfirmOver<'_>, kinds: &[(i64, cratarr_domain::settings::LibraryKind)]) -> Result<usize> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        // A sure copy is a main library's or own music's, never an Incoming arrival's nor a parked library's (AC3, C15).
        let sure = |folder: FolderKey| cratarr_domain::serve::library::kind_in(kinds, folder).0 != cratarr_domain::settings::LibraryKind::Incoming;
        self.catalogue_file().write_blocking(|tx| {
            let records: BTreeSet<i64> = match over {
                holding::ConfirmOver::Records(records) => records.iter().copied().collect(),
                holding::ConfirmOver::Tracks(tracks) => {
                    let mut st = tx.prepare_cached("SELECT record FROM tracks WHERE id = ?1 AND record IS NOT NULL")?;
                    let mut out = BTreeSet::new();
                    for track in tracks {
                        out.extend(st.query_row([track], |r| r.get::<_, i64>(0)).optional()?);
                    }
                    out
                }
                holding::ConfirmOver::Every => tx
                    .prepare_cached("SELECT DISTINCT subject FROM \"references\" WHERE how = 'search'")?
                    .query_map([], |r| r.get::<_, String>(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()?
                    .iter()
                    .filter_map(|subject| cratarr_domain::ids::served::record_number(subject))
                    .collect(),
            };
            records.into_iter().map(|record| holding::confirm_paired_in(tx, record, &sure)).sum::<Result<usize>>()
        })
    }

    fn sourced_records(&self, only: Option<&str>) -> Result<HashSet<String>> {
        let db = self.reader()?;
        let mut st = db.prepare_cached(match only {
            Some(_) => "SELECT DISTINCT subject FROM \"references\" WHERE subject = ?1",
            None => "SELECT DISTINCT subject FROM \"references\" WHERE subject LIKE 'al-%'",
        })?;
        let rows = st.query_map(rusqlite::params_from_iter(only), |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    #[cfg(any(test, feature = "test-utils"))]
    fn references_missing_for_tests(&self) -> Vec<i64> {
        let sure = |folder: i64| cratarr_domain::serve::library::kind_in(&[], cratarr_domain::ids::FolderKey::of_row(folder)).0 != cratarr_domain::settings::LibraryKind::Incoming;
        self.issues_known(None, &sure)
            .unwrap()
            .into_iter()
            .filter(|k| {
                let record = cratarr_domain::issues::Record { id: ids::record(k.record), title: k.title.clone(), had: k.had, live: true };
                cratarr_domain::issues::references_missing(&record, &k.references).is_some()
            })
            .map(|k| k.record)
            .collect()
    }

    fn record_named_by(&self, group: Option<&str>, page: Option<&str>) -> Result<Option<i64>> {
        let read = |db: &Connection| -> Result<Option<i64>> {
            if let Some(g) = group.map(str::to_ascii_lowercase).filter(|g| records::is_mbid(g))
                && let Some(record) = records::group_record_in(db, &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", &g))?
            {
                return Ok(Some(record));
            }
            match page {
                Some(page) => records::page_record_in(db, page),
                None => Ok(None),
            }
        };
        read(&*self.reader()?)
    }

    fn by_reference(&self, albums: &[(cratarr_catalogue::catalogue::identity::Ref, &str, &str)], artists: &[cratarr_catalogue::catalogue::identity::Ref]) -> Result<records::ByReference> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<records::ByReference> {
            let mut records = Vec::with_capacity(albums.len());
            for (r, ..) in albums {
                records.push(records::found_by_reference(db, &records::Listing { refs: vec![r.clone()], ..records::Listing::default() })?);
            }
            // F11.2: a row no reference names that a record the house has of its artist and title is one album with names that record,
            // as an open of it joins it (`keep_listing_in`): never shown beside it. RG5: the rows judged together, as a list's (X8).
            let mut names = None;
            let asked: Vec<(&[cratarr_catalogue::catalogue::identity::Ref], &str, &str, Option<&str>)> = albums.iter().map(|(r, artist, title)| (std::slice::from_ref(r), *artist, *title, None)).collect();
            for (i, joined) in records::had_by_names_in(db, &asked, 0, &mut names)?.into_iter().enumerate() {
                if records[i].is_none() {
                    records[i] = joined.map(|(had, _)| had);
                }
            }
            let wanted: Vec<i64> = records.iter().flatten().copied().collect::<std::collections::BTreeSet<_>>().into_iter().collect();
            let read: std::collections::HashMap<i64, records::Requested> = records::read_records_in(db, &wanted, &mut names)?.into_iter().map(|q| (q.row.id, q)).collect();
            let unheld: Vec<usize> = (0..albums.len()).filter(|&i| records[i].is_none()).collect();
            let rows: Vec<records::Asked<'_>> = unheld.iter().map(|&i| &albums[i]).map(|(r, artist, title)| (records::ROW, vec![(r.source.clone(), r.kind.clone(), r.value.clone())], *artist, *title)).collect();
            let mut named = vec![None; albums.len()];
            for (i, held) in unheld.into_iter().zip(records::held_by_names_in(db, &rows, &Default::default(), &mut names)?) {
                named[i] = held;
            }
            let mut people = Vec::with_capacity(artists.len());
            for r in artists {
                let held = records::subjects_in(db, r)?.iter().find_map(|s| ids::artist_number(s));
                people.push(match held {
                    Some(artist) => Some((artist, db.prepare_cached(&format!("SELECT ?1 IN ({LIBRARY_ARTISTS})"))?.query_row([artist], |row| row.get::<_, bool>(0))?)),
                    None => None,
                });
            }
            Ok(records::ByReference { records, read, artists: people, named })
        };
        read(&*self.reader()?)
    }

    fn references_of(&self, subject: &str) -> Result<Vec<(cratarr_catalogue::catalogue::identity::Ref, records::ReferenceRow)>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT source, kind, value, at, how, confirmed, read_at FROM \"references\" WHERE subject = ?1 ORDER BY source, kind, value")?;
        let rows = st.query_map([subject], |r| {
            Ok((cratarr_catalogue::catalogue::identity::Ref { source: r.get(0)?, kind: r.get(1)?, value: r.get(2)? }, records::ReferenceRow { at: r.get(3)?, how: r.get(4)?, confirmed: r.get(5)?, read_at: r.get(6)? }))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn let_go_searched(&self, tx: &CatalogueTx, subject: &str, source: &str, kind: &str) -> Result<usize> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        Ok(tx.execute("DELETE FROM \"references\" WHERE subject = ?1 AND source = ?2 AND kind = ?3 AND how = 'search'", params![subject, source, kind])?)
    }

    fn set_reference(&self, tx: &CatalogueTx, subject: &str, r: &cratarr_catalogue::catalogue::identity::Ref, how: &str) -> Result<bool> {
        let kept = records::put_reference(tx, subject, r, how, now(), how == "hand")?.kept();
        // RG3 (PA3): a release or a release group pasted by hand: a row joined to the record by its names alone that names another of
        // that kind is given back, as where the files name one.
        if kept
            && how == "hand"
            && r.source == "musicbrainz"
            && (r.kind == "release" || r.kind == "release-group")
            && let Some(record) = ids::record_number(subject)
        {
            records::give_back_others_in(tx, record, &[(r.source.clone(), r.kind.clone(), r.value.clone())], now())?;
        }
        Ok(kept)
    }

    fn confirm_reference(&self, tx: &CatalogueTx, subject: &str, source: &str) -> Result<usize> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        Ok(tx.execute("UPDATE \"references\" SET how = 'hand' WHERE subject = ?1 AND source = ?2 AND how = 'search'", params![subject, source])?)
    }

    fn set_checked_by_hand(&self, tx: &CatalogueTx, record: i64, checked: bool) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute("UPDATE records SET checked_by_hand = ?2 WHERE id = ?1", params![record, checked])?;
        Ok(())
    }

    fn subject_of(&self, r: &cratarr_catalogue::catalogue::identity::Ref) -> Result<Vec<String>> {
        records::subjects_in(&*self.reader()?, r)
    }
}

impl CatalogueTracklists for Catalogue {
    fn records_picked(&self) -> Result<std::collections::HashSet<i64>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT id FROM records WHERE counted_by_hand != 0 AND counting IS NOT NULL")?;
        Ok(st.query_map([], |r| r.get::<_, i64>(0))?.collect::<rusqlite::Result<_>>()?)
    }

    fn keep_list(&self, tx: &CatalogueTx, record: i64, r: &Reference, tracks: &[RefTrack], at: i64) -> Result<()> {
        lists::keep_list_in(tx, record, r, tracks, at)?;
        Ok(())
    }

    fn list_by_name(&self, record: i64, names: &str) -> Result<Option<(Reference, Vec<RefTrack>)>> {
        lists::by_name_in(&*self.reader()?, record, names)
    }

    fn keep_list_by_name(&self, tx: &CatalogueTx, record: i64, names: &str, from: &Reference, tracks: &[RefTrack], at: i64) -> Result<()> {
        lists::keep_by_name_in(tx, record, names, from, tracks, at)
    }

    fn forget_list(&self, tx: &CatalogueTx, record: i64, r: &Reference) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute(
            "DELETE FROM reference_tracks WHERE record = ?1 AND source = ?2 AND kind = ?3 AND value = ?4",
            params![record, r.source, r.kind, r.value],
        )?;
        Ok(())
    }

    fn pick_list(&self, tx: &CatalogueTx, record: i64, r: Option<&Reference>) -> Result<bool> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let (source, of) = match r {
            Some(r) => (Some(r.source.as_str()), Some(format!("{}{APART}{}", r.kind, r.value))),
            None => (None, None),
        };
        let changed = tx.execute(
            "UPDATE records SET counting = ?2, counting_ref = ?3, counted_by_hand = ?4
              WHERE id = ?1 AND (counting IS NOT ?2 OR counting_ref IS NOT ?3 OR counted_by_hand IS NOT ?4)",
            params![record, source, of, r.is_some()],
        )?;
        Ok(changed > 0)
    }

    fn due_for_read(&self, since: i64) -> Result<Option<i64>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        self.catalogue_file().read_blocking("due_for_read", |c| Ok(c
            .query_row(
                "SELECT n.id FROM records n
                  WHERE n.merged_into IS NULL AND n.retired_at IS NULL
                    AND NOT EXISTS (SELECT 1 FROM tracks t WHERE t.record = n.id AND t.retired_at IS NULL)
                    AND EXISTS (SELECT 1 FROM \"references\" r WHERE r.subject = 'al-' || n.id
                                  AND r.source <> 'bandcamp' AND r.kind IN ('release', 'release-group', 'master')
                                  AND (r.how <> 'search' OR r.confirmed = 1))
                    AND COALESCE((SELECT max(k.at) FROM reference_tracks k WHERE k.record = n.id), 0) < ?1
                    AND COALESCE((SELECT max(f.at) FROM facts f WHERE f.record = n.id AND f.fact = 'read'), 0) < ?1
                  ORDER BY n.id LIMIT 1",
                [since],
                |r| r.get(0),
            )
            .optional()?))
    }

    fn picked(&self, record: i64) -> Result<Option<Reference>> {
        lists::pick_in(&*self.reader()?, record)
    }

    fn let_go_masters(&self, tx: &CatalogueTx, record: i64, r: &Ref) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let mut found = tx.prepare_cached("SELECT value FROM \"references\" WHERE subject = ?1 AND source = ?2 AND kind = 'master' AND value <> ?3 AND how <> 'hand'")?;
        let found: Vec<String> = found.query_map(params![ids::record(record), r.source, r.value], |row| row.get(0))?.collect::<rusqlite::Result<_>>()?;
        for master in found {
            tx.execute("DELETE FROM \"references\" WHERE subject = ?1 AND source = ?2 AND kind = 'master' AND value = ?3", params![ids::record(record), r.source, master])?;
            tx.execute("DELETE FROM reference_tracks WHERE record = ?1 AND source = ?2 AND kind = 'master' AND value = ?3", params![record, r.source, master])?;
        }
        Ok(())
    }

    fn reference_tracks(&self, record: i64) -> Result<Vec<(String, Vec<RefTrack>)>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<Vec<(String, Vec<RefTrack>)>> {
            let mut st = db.prepare_cached("SELECT source, tracks FROM reference_tracks WHERE record = ?1 ORDER BY source")?;
            let rows: Vec<(String, String)> = st.query_map([record], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
            rows.into_iter().map(|(source, tracks)| Ok((source, serde_json::from_str(&tracks)?))).collect()
        };
        // Z11: a record's page, which reads them, never waits on the writer.
        read(&*self.reader()?)
    }

    fn lists_to_read(&self, n: usize) -> Result<Vec<(i64, String)>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT record, release FROM lists_to_read ORDER BY tries, record LIMIT ?1")?;
        let rows = st.query_map([n as i64], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn list_read(&self, tx: &CatalogueTx, record: i64) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute("DELETE FROM lists_to_read WHERE record = ?1", [record])?;
        Ok(())
    }

    fn list_failed(&self, tx: &CatalogueTx, record: i64, most: i64) -> Result<bool> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        // SE1: the try counted and, past the most, the list given up, in one transaction.
        tx.execute("UPDATE lists_to_read SET tries = tries + 1 WHERE record = ?1", [record])?;
        Ok(tx.execute("DELETE FROM lists_to_read WHERE record = ?1 AND tries >= ?2", params![record, most])? > 0)
    }

    fn set_reference_tracks(&self, tx: &CatalogueTx, record: i64, source: &str, tracks: &[RefTrack]) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let record = crate::records::merged_end(tx, record)?.unwrap_or(record);
        tx.execute(
            "INSERT OR REPLACE INTO reference_tracks (record, source, tracks, at) VALUES (?1, ?2, ?3, ?4)",
            params![record, source, serde_json::to_string(tracks)?, now()],
        )?;
        Ok(())
    }

    fn set_counting(&self, tx: &CatalogueTx, record: i64, source: Option<&str>, by_hand: bool) -> Result<bool> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        // Nothing is worked out (VR10): a count by anything but a hand writes nothing.
        if !by_hand {
            return Ok(false);
        }
        let changed = tx.execute("UPDATE records SET counting = ?2, counting_ref = NULL, counted_by_hand = ?3 WHERE id = ?1", params![record, source, source.is_some()])?;
        Ok(changed > 0)
    }
}

impl CatalogueHoldings for Catalogue {
    fn editions_near(&self, record: i64) -> Result<Vec<i64>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        use cratarr_domain::identity::title_key;
        let read = |db: &Connection| -> Result<Vec<i64>> {
            let mut out = BTreeSet::new();
            let mut st = db.prepare_cached(
                "SELECT DISTINCT b.subject FROM \"references\" a JOIN \"references\" b
                   ON b.source = 'musicbrainz' AND b.kind = 'release-group' AND lower(b.value) = lower(a.value) AND b.subject != a.subject
                 WHERE a.subject = ?1 AND a.source = 'musicbrainz' AND a.kind = 'release-group'",
            )?;
            for subject in st.query_map([ids::record(record)], |r| r.get::<_, String>(0))? {
                if let Some(r) = ids::record_number(&subject?) {
                    out.insert(r);
                }
            }
            let title: Option<String> = db.prepare_cached("SELECT COALESCE(title, '') FROM records WHERE id = ?1")?.query_row([record], |r| r.get(0)).optional()?;
            let key = title.map(|t| title_key(&t)).unwrap_or_default();
            if !key.is_empty() {
                let mut st = db.prepare_cached(
                    "SELECT DISTINCT r.id, COALESCE(r.title, '') FROM record_artists a JOIN record_artists b ON b.artist = a.artist JOIN records r ON r.id = b.record
                     WHERE a.record = ?1 AND b.record != ?1 AND r.merged_into IS NULL AND r.retired_at IS NULL",
                )?;
                for row in st.query_map([record], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
                    let (id, title) = row?;
                    if title_key(&title) == key {
                        out.insert(id);
                    }
                }
            }
            out.remove(&record);
            Ok(out.into_iter().collect())
        };
        read(&*self.reader()?)
    }

    fn copies_of(&self, records: &[i64], library: &dyn Fn(i64) -> Library) -> Result<HashMap<i64, holding::Copies>> {
        self.copies_held(&records.iter().map(|&r| (r, r)).collect::<Vec<_>>(), library)
    }

    fn requested_held(
        &self,
        records: &[i64],
        library: &dyn Fn(i64) -> Library,
    ) -> Result<(HashMap<i64, crate::discography_catalogue::records::Requested>, HashMap<i64, holding::Copies>)> {
        let read = |c: &mut Connection| -> Result<(HashMap<i64, crate::discography_catalogue::records::Requested>, HashMap<i64, holding::Copies>)> {
            let tx = c.transaction()?;
            let read = crate::discography_catalogue::records::requested_in(&tx, records)?;
            let asked: Vec<(i64, i64)> = read.values().filter_map(|q| Some((q.row.id, q.holder?))).collect();
            let copies = holding::held_in(&tx, &asked, library)?;
            tx.commit()?;
            Ok((read, copies))
        };
        read(&mut *self.reader()?)
    }

    fn copies_held(&self, asked: &[(i64, i64)], library: &dyn Fn(i64) -> Library) -> Result<HashMap<i64, holding::Copies>> {
        let read = |c: &mut Connection| -> Result<HashMap<i64, holding::Copies>> {
            let tx = c.transaction()?;
            let out = holding::held_in(&tx, asked, library)?;
            tx.commit()?;
            Ok(out)
        };
        read(&mut *self.reader()?)
    }

    fn held_in_set(&self, records: &[i64], off: &[i64]) -> Result<std::collections::HashSet<i64>> {
        if records.is_empty() {
            return Ok(std::collections::HashSet::new());
        }
        let read = |c: &Connection| -> Result<std::collections::HashSet<i64>> {
            let ids = records.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
            let off = off.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
            let mut st = c.prepare(&format!(
                "SELECT DISTINCT t.record FROM files f JOIN tracks t ON t.id = f.track
                 WHERE t.record IN ({ids}) AND t.retired_at IS NULL AND {} AND f.folder NOT IN ({off})",
                cratarr_store::catalogue::PRESENT_F
            ))?;
            Ok(st.query_map([], |r| r.get::<_, i64>(0))?.collect::<rusqlite::Result<_>>()?)
        };
        read(&*self.reader()?)
    }

    fn records_held_in(&self, folders: &[FolderKey]) -> Result<Vec<i64>> {
        let read = |c: &Connection| -> Result<Vec<i64>> {
            let mut st = c.prepare_cached(&format!(
                "SELECT DISTINCT t.record FROM files f JOIN tracks t ON t.id = f.track WHERE f.folder = ?1 AND t.retired_at IS NULL AND {} ORDER BY t.record",
                cratarr_store::catalogue::PRESENT_F
            ))?;
            let mut out = Vec::new();
            for folder in folders {
                out.extend(st.query_map([folder.number()], |r| r.get::<_, i64>(0))?.collect::<rusqlite::Result<Vec<i64>>>()?);
            }
            out.sort_unstable();
            out.dedup();
            Ok(out)
        };
        read(&*self.reader()?)
    }

    fn copy_files(&self, record: i64) -> Result<BTreeMap<i64, Vec<cratarr_domain::facts::Present>>> {
        holding::copy_files_in(&*self.reader()?, record)
    }

    fn only_placed_copies(&self, records: &[i64]) -> Result<std::collections::HashSet<i64>> {
        // SE2: what was placed and the files are the catalogue's (a record's end the discography's, read by `merged_end`).
        let _catalogue = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        let db = self.reader()?;
        let placed = records::placed_in(&db)?;
        let mut out = std::collections::HashSet::new();
        for &asked in records {
            let Some(record) = crate::records::merged_end(&db, asked)? else { continue };
            let files: Vec<(i64, String)> = db
                .prepare_cached(&format!("SELECT f.folder, f.rel FROM files f JOIN tracks t ON t.id = f.track WHERE t.record = ?1 AND t.retired_at IS NULL AND {}", cratarr_store::catalogue::PRESENT_F))?
                .query_map([record], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            if !files.is_empty() && files.iter().all(|f| records::expected_of(&placed, std::slice::from_ref(f)).is_some_and(|(_, by)| by == record)) {
                out.insert(asked);
            }
        }
        Ok(out)
    }

    #[expect(clippy::excessive_nesting, reason = "over the limit when it was set (decision 0117)")]
    fn editions_of(&self, records: &[i64], folders: &[FolderKey]) -> Result<std::collections::HashMap<i64, Vec<i64>>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        use cratarr_domain::identity::fold;
        if records.is_empty() || folders.is_empty() {
            return Ok(std::collections::HashMap::new());
        }
        let read = |db: &Connection| -> Result<std::collections::HashMap<i64, Vec<i64>>> {
            let rows: Vec<(i64, String, String)> = db
                .prepare(&format!("SELECT id, COALESCE(artist, ''), COALESCE(title, '') FROM records WHERE id IN ({})", records::id_list(records)))?
                .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            // WM.15 (b): a record whose files name no album (none, or a site's stamp) is asked by its artist alone; the join that
            // follows needs its artist and every track by title (`join_had_in`).
            let untitled: Vec<(i64, String)> =
                rows.iter().filter(|(_, artist, title)| !fold(artist).is_empty() && (fold(title).is_empty() || title == records::UNKNOWN_ALBUM)).map(|(id, artist, _)| (*id, fold(artist))).collect();
            let asked: Vec<(i64, String)> = rows
                .into_iter()
                .filter(|(_, artist, title)| !fold(artist).is_empty() && !fold(title).is_empty() && title != records::UNKNOWN_ALBUM)
                .map(|(id, artist, title)| (id, records::names_of(&artist, &title)))
                .collect();
            let keys: std::collections::BTreeSet<String> = asked.iter().map(|(_, names)| names.clone()).collect();
            let mut named: std::collections::HashMap<String, Vec<i64>> = std::collections::HashMap::new();
            if !keys.is_empty() {
                let sql = format!(
                    "SELECT id, names, COALESCE(artist, ''), COALESCE(title, '') FROM records WHERE (names IN ({}) OR names IS NULL) AND merged_into IS NULL AND retired_at IS NULL ORDER BY id",
                    records::quoted_list(keys.iter().cloned())
                );
                for row in db.prepare(&sql)?.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))? {
                    let (id, names, artist, title) = row?;
                    let names = names.unwrap_or_else(|| records::names_of(&artist, &title));
                    if keys.contains(&names) {
                        named.entry(names).or_default().push(id);
                    }
                }
            }
            let mut there = db.prepare(&format!(
                "SELECT EXISTS (SELECT 1 FROM tracks t JOIN files f ON f.track = t.id WHERE t.record = ?1 AND t.retired_at IS NULL AND {} AND f.folder IN ({}))",
                cratarr_store::catalogue::PRESENT_F,
                records::id_list(&folders.iter().map(|f| f.number()).collect::<Vec<_>>())
            ))?;
            let mut out = std::collections::HashMap::new();
            for (id, names) in asked {
                let mut others = Vec::new();
                for &other in named.get(&names).into_iter().flatten() {
                    if other != id && there.query_row([other], |r| r.get::<_, bool>(0))? {
                        others.push(other);
                    }
                }
                if !others.is_empty() {
                    out.insert(id, others);
                }
            }
            if !untitled.is_empty() {
                let mut by_artist: std::collections::HashMap<String, Vec<i64>> = std::collections::HashMap::new();
                for row in db
                    .prepare("SELECT id, COALESCE(artist, ''), COALESCE(title, '') FROM records WHERE merged_into IS NULL AND retired_at IS NULL ORDER BY id")?
                    .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?
                {
                    let (id, artist, title) = row?;
                    if !fold(&title).is_empty() && title != records::UNKNOWN_ALBUM {
                        by_artist.entry(fold(&artist)).or_default().push(id);
                    }
                }
                for (id, artist) in untitled {
                    let mut others = Vec::new();
                    for &other in by_artist.get(&artist).into_iter().flatten() {
                        if other != id && there.query_row([other], |r| r.get::<_, bool>(0))? {
                            others.push(other);
                        }
                    }
                    if !others.is_empty() {
                        out.insert(id, others);
                    }
                }
            }
            Ok(out)
        };
        read(&*self.reader()?)
    }
}

impl CataloguePlacing for Catalogue {
    fn names_from_record(
        &self,
        folder: FolderKey,
        dir: &str,
        deciding: &[i64],
        title: &dyn Fn(i64) -> Option<String>,
        served: &dyn Fn(&[i64]) -> HashMap<i64, String>,
        library: &dyn Fn(i64) -> Library,
    ) -> Result<Vec<(String, cratarr_domain::naming::Tags)>> {
        let files = self.album_tags(folder, dir)?;
        let prefix = format!("{dir}/");
        let inside = |rel: &str| rel.strip_prefix(&prefix).unwrap_or(rel).to_string();
        let rels: Vec<String> = files.iter().map(|(rel, _)| rel.clone()).collect();
        let record = record_of(&*self.reader()?, folder, &rels)?;
        let Some(record) = record else {
            // No record yet: its own values through the rule, never a raw stamp.
            return Ok(files.iter().map(|(rel, tags)| (inside(rel), adding::tags_of(&cratarr_domain::naming::TAGS.map(|n| (n, adding::own(tags, n)))))).collect());
        };
        let names = self.record_names(record, title, served, library)?;
        let db = self.reader()?;
        let present: Vec<Present> = rels.iter().map(|rel| cratarr_catalogue::catalogue::provenance::present_in(&db, folder, rel)).collect::<Result<_>>()?;
        // The place each file pairs with on the record's lists, where its track has none of its own.
        let mut listed: Vec<Option<RefTrack>> = vec![None; rels.len()];
        for list in &names.lists {
            for (t, f) in pairs_with(list, &present) {
                if listed[f].is_none() {
                    listed[f] = Some(list[t].clone());
                }
            }
        }
        let decides = deciding.contains(&folder.number());
        // The copy's own year where the record knows none: its files' by majority, each file's the first of its original date and its
        // date with a year by the one rule, as naming reads them: a placeholder is none.
        let year_of = |tags: &[(String, String)]| ["originaldate", "date"].into_iter().find_map(|name| adding::own(tags, name).and_then(|d| cratarr_rules::hygiene::year(&d)));
        let own_year = most(files.iter().filter_map(|(_, tags)| year_of(tags)).map(|y| y.to_string()));
        let year = names.year.map(|y| y.to_string()).or(own_year);
        let mut place = db.prepare_cached("SELECT t.id, t.disc, t.number FROM files f JOIN tracks t ON t.id = f.track WHERE f.folder = ?1 AND f.rel = ?2 AND t.retired_at IS NULL")?;
        let mut other = db.prepare_cached(&format!("SELECT f.folder, f.rel FROM files f WHERE f.track = ?1 AND f.folder <> ?2 AND {PRESENT_F} ORDER BY f.folder, f.rel"))?;
        let mut out = Vec::with_capacity(files.len());
        for (i, (rel, tags)) in files.iter().enumerate() {
            let (track, disc, number): (Option<i64>, Option<u32>, Option<u32>) =
                place.query_row(params![folder.number(), rel], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?.unwrap_or((None, None, None));
            let shown = || {
                let p = &present[i];
                if p.title.is_empty() { p.named.first().cloned() } else { Some(p.title.clone()) }
            };
            let deciding_title = match (track, decides) {
                (Some(t), false) => {
                    let elsewhere: Vec<(i64, String)> = other.query_map(params![t, folder.number()], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
                    match elsewhere.into_iter().find(|(f, _)| deciding.contains(f)) {
                        Some((f, r)) => {
                            let p = cratarr_catalogue::catalogue::provenance::present_in(&db, FolderKey::of_row(f), &r)?;
                            if p.title.is_empty() { p.named.first().cloned() } else { Some(p.title) }
                        }
                        None => None,
                    }
                }
                _ => None,
            };
            let list = listed[i].as_ref();
            let file_title = match (decides, deciding_title) {
                (true, _) => shown(),
                (false, Some(t)) => Some(t),
                (false, None) => list.map(|t| t.title.clone()).or_else(shown),
            };
            // Its track's place; else the place it pairs with on the record's list; else its own numbers through the rule (a track the
            // record has given no place yet), its name's leading number among them.
            let (disc, number) = match number {
                Some(n) => (disc, Some(n)),
                None => match list {
                    Some(t) => (Some(t.disc), Some(t.position)),
                    None => (present[i].disc.or(disc), present[i].number),
                },
            };
            let fields = [
                ("albumartist", names.credit.clone().or_else(|| adding::own(tags, "albumartist"))),
                ("album", names.title.clone().or_else(|| adding::own(tags, "album"))),
                ("artist", adding::own(tags, "artist").or_else(|| names.credit.clone())),
                ("title", file_title),
                ("tracknumber", number.map(|n| n.to_string())),
                ("discnumber", disc.filter(|_| number.is_some()).map(|d| d.to_string())),
                ("originaldate", year.clone()),
            ];
            out.push((inside(rel), adding::tags_of(&fields)));
        }
        Ok(out)
    }

    fn record_names(&self, record: i64, title: &dyn Fn(i64) -> Option<String>, served: &dyn Fn(&[i64]) -> HashMap<i64, String>, library: &dyn Fn(i64) -> Library) -> Result<RecordNames> {
        let Some(read) = self.record_read(record, library)? else { return Ok(RecordNames { credit: None, title: None, year: None, lists: Vec::new() }) };
        let ids: Vec<i64> = read.artists.iter().map(|(id, _)| *id).collect();
        let named = served(&ids);
        let artists: Vec<&str> = read.artists.iter().map(|(id, name)| named.get(id).map_or(name.as_str(), String::as_str)).collect();
        let credit = Some(cratarr_rules::names::credit_text(&artists.iter().map(|a| (*a, None)).collect::<Vec<_>>())).filter(|c| !c.trim().is_empty());
        let stored = Some(read.row.title.clone()).filter(|t| !t.trim().is_empty() && t != "[Unknown Album]").and_then(|t| fact_value("album", &t));
        let lists: Vec<Vec<RefTrack>> = match &read.pick {
            Some(p) => read.lists.iter().filter(|l| &l.reference == p).map(|l| l.tracks.clone()).collect(),
            None => read.lists.iter().filter(|l| !l.guessed && !l.tracks.is_empty()).map(|l| l.tracks.clone()).collect(),
        };
        Ok(RecordNames { credit, title: title(read.row.id).or(stored), year: read.year().value, lists })
    }

    fn expect_record(&self, tx: &CatalogueTx, folder: FolderKey, dir: &str, record: i64) -> Result<bool> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let (dir, at) = (dir.trim_matches('/'), now());
        let kept = tx.execute(
            "INSERT INTO expected (folder, dir, record, at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (folder, dir) DO UPDATE SET record = excluded.record, at = excluded.at WHERE expected.record = excluded.record OR expected.at < ?5",
            params![folder.number(), dir, record, at, at - EXPECTED_SECS],
        )? > 0;
        if !kept {
            tracing::warn!(target: "library", folder = folder.number(), dir, record, "a folder another record is expected in: not expected for this one too");
        } else {
            // The placement row, which outlives the week (WM.13, COU.18): said with the expectation, by the fetcher's one call.
            self.place_copy(tx, folder, dir, record)?;
        }
        Ok(kept)
    }

    fn place_copy(&self, tx: &CatalogueTx, folder: FolderKey, dir: &str, record: i64) -> Result<()> {
        let dir = dir.trim_matches('/');
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        cratarr_catalogue::placements::copy_placed(tx, cratarr_domain::ids::FolderId::from_raw(folder.number()), dir, record)
    }

    fn record_placed_in(&self, dir: &std::path::Path, since: i64) -> Result<Option<i64>> {
        let Some((folder, rel)) = self.place_of_path(dir) else { return Ok(None) };
        let db = self.reader()?;
        let found: Option<i64> = db
            .prepare_cached(&format!(
                "SELECT t.record FROM files f JOIN tracks t ON t.id = f.track
                 WHERE f.folder = ?1 AND substr(f.rel, 1, length(?2) + 1) = ?2 || '/' AND COALESCE(f.came, 0) >= ?3 AND {} AND t.retired_at IS NULL
                   AND t.record IS NOT NULL
                 GROUP BY t.record ORDER BY count(*) DESC, t.record LIMIT 1",
                cratarr_store::catalogue::PRESENT_F
            ))?
            .query_row(params![folder, rel, since], |r| r.get(0))
            .optional()?;
        match found {
            Some(record) => crate::records::merged_end(&db, record),
            None => Ok(None),
        }
    }
}

impl CatalogueRecordRows for Catalogue {
    fn said(&self, tx: &CatalogueTx, record: i64, fact: &str, source: &str, of: &str, value: Option<&str>, at: i64) -> Result<()> {
        facts::said_in(tx, record, fact, source, of, value, at)
    }

    fn facts_said(&self, record: i64) -> Result<Vec<facts::Said>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let read = |db: &Connection| -> Result<Vec<facts::Said>> {
            Ok(db
                .prepare_cached("SELECT fact, source, ref, value, at FROM facts WHERE record = ?1 ORDER BY fact, source, ref")?
                .query_map([record], |r| Ok(facts::Said { fact: r.get(0)?, source: r.get(1)?, of: r.get(2)?, value: r.get(3)?, at: r.get(4)? }))?
                .collect::<rusqlite::Result<_>>()?)
        };
        read(&*self.reader()?)
    }

    fn record_read(&self, id: i64, library: &dyn Fn(i64) -> Library) -> Result<Option<holding::RecordRead>> {
        let read = |c: &mut Connection| -> Result<Option<holding::RecordRead>> {
            let tx = c.transaction()?;
            let out = holding::record_read_in(&tx, id, library)?;
            tx.commit()?;
            Ok(out)
        };
        read(&mut *self.reader()?)
    }

    fn issues_known(&self, only: Option<i64>, sure: &dyn Fn(i64) -> bool) -> Result<Vec<issues_known::RecordKept>> {
        issues_known::known_in(&*self.reader()?, only, sure)
    }

    fn named_now(&self, old: &str) -> Option<String> {
        use rusqlite::OptionalExtension;
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        // On a reader (S4.5): none on any failure, as ever.
        let db = self.plain_reader()?;
        let of = |sql: &str, key: &dyn rusqlite::ToSql| db.prepare_cached(sql).ok()?.query_row([key], |r| r.get::<_, i64>(0)).optional().ok().flatten();
        if let Some(track) = cratarr_rules::ids::track_of(old) {
            return of("SELECT id FROM track_moved WHERE old = ?1", &track).map(cratarr_rules::ids::song);
        }
        if old.starts_with(cratarr_rules::ids::ARTIST) {
            return of("SELECT id FROM artist_moved WHERE old = ?1", &old).map(cratarr_domain::ids::served::artist);
        }
        of("SELECT record FROM album_moved WHERE old = ?1 AND form = 'id'", &old).map(cratarr_domain::ids::served::record)
    }

    fn records_unsettled(&self) -> bool {
        self.reader()
            .ok()
            .and_then(|db| db.prepare_cached("SELECT 1 FROM tracks WHERE (record IS NULL OR back IS NOT NULL) AND retired_at IS NULL LIMIT 1").and_then(|mut st| st.exists([])).ok())
            .unwrap_or(false)
    }

    fn records_unsettled_held(&self) -> bool {
        self.reader()
            .ok()
            .and_then(|db| {
                db.prepare_cached(&format!(
                    "SELECT 1 FROM tracks t WHERE (t.record IS NULL OR t.back IS NOT NULL) AND t.retired_at IS NULL
                       AND EXISTS (SELECT 1 FROM files f WHERE f.track = t.id AND {PRESENT_F}) LIMIT 1"
                ))
                .and_then(|mut st| st.exists([]))
                .ok()
            })
            .unwrap_or(true)
    }

    fn reading_albums(&self) {
        self.read_half_way().store(self.copies_are_moving(), Ordering::SeqCst);
    }

    fn requested(&self, records: &[i64]) -> Result<std::collections::HashMap<i64, records::Requested>> {
        records::requested_in(&*self.reader()?, records)
    }

    fn record(&self, id: i64) -> Result<Option<records::RecordRow>> {
        let read = |db: &Connection| -> Result<Option<records::RecordRow>> {
            Ok(match crate::records::merged_end(db, id)? {
                Some(id) => records::record_in(db, id)?,
                None => None,
            })
        };
        read(&*self.reader()?)
    }

    fn keep_types(&self, tx: &CatalogueTx, types: &[(i64, String)]) -> Result<usize> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let mut changed = 0;
        {
            let mut st = tx.prepare_cached("UPDATE records SET typed = ?2 WHERE id = ?1 AND typed IS NOT ?2")?;
            for (record, kind) in types {
                let typed = st.execute(params![record, kind])?;
                if typed > 0 {
                    records::give_back_joins_in(tx, *record, kind, now())?;
                }
                changed += typed;
            }
        }
        Ok(changed)
    }

    fn merge(&self, tx: &CatalogueTx, a: i64, b: i64) -> Result<i64> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let (a, b) = (crate::records::merged_end(tx, a)?.context("no such record")?, crate::records::merged_end(tx, b)?.context("no such record")?);
        // Into the one that holds tracks, else the live one (R17: `merge_records_in` refuses a retired record as the end), else the
        // older.
        let key = |id: i64| -> Result<(bool, bool, i64)> {
            let retired: bool = tx.query_row("SELECT retired_at IS NOT NULL FROM records WHERE id = ?1", [id], |r| r.get(0))?;
            Ok((!had(tx, id)?, retired, id))
        };
        let into = if key(a)? <= key(b)? { a } else { b };
        records::merge_records_in(tx, if into == a { b } else { a }, into)?;
        Ok(into)
    }

    fn learn_from_read(&self, tx: &CatalogueTx, record: i64, read: &cratarr_catalogue::catalogue::identity::Ref, also: &[cratarr_catalogue::catalogue::identity::Ref], artists: &[(cratarr_catalogue::catalogue::identity::Ref, String, bool)]) -> Result<i64> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let at = now();
        let Some(record) = crate::records::merged_end(tx, record)? else { return Ok(record) };
        let had_now = had(tx, record)?;
        let mut record = records::masters_read_in(tx, record, read, also, had_now, at)?;
        // A had record takes nothing more by its read.
        if !had_now {
            record = records::pages_read_in(tx, record, also, at)?;
            records::release_read_in(tx, record, also, at)?;
            if !artists.is_empty() {
                records::credit_release_in(tx, record, artists, at)?;
            }
        }
        // MATCH.13: a record's reference read: a record not had and the had record of one release group are one, at once.
        records::join_not_had_in(tx, record)
    }

    fn record_for_request(&self, tx: &CatalogueTx, w: &records::Wanted) -> Result<i64> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let at = now();
        let record = records::request_record_in(tx, w, at)?.record;
        tx.execute(records::OPENED, params![record, at])?;
        Ok(record)
    }
}

impl CatalogueForgetting for Catalogue {
    fn forget_quiet_rows(&self, now: i64, job: &cratarr_core::run::job::Job) -> Result<usize> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let mut gone = 0;
        self.catalogue_file().write_in_turns(job, |tx| {
            let n = tx.execute(
                "DELETE FROM artist_rows WHERE (artist, source, ref_kind, ref_value) IN
                   (SELECT artist, source, ref_kind, ref_value FROM artist_rows WHERE at < ?1 LIMIT ?2)",
                rusqlite::params![now - artist_rows::ROWS_KEPT, artist_rows::FORGET_SLICE],
            )?;
            gone += n;
            Ok(i64::try_from(n).is_ok_and(|n| n == artist_rows::FORGET_SLICE))
        })?;
        Ok(gone)
    }

    fn forget_quiet_labels(&self, tx: &CatalogueTx, now: i64, protected: &BTreeSet<i64>) -> Result<Vec<i64>> {
        // SE2: the labels are the records'; each one's tombstone (`forgotten`) the catalogue's.
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute("DELETE FROM labels_bare WHERE label IN (SELECT label FROM record_labels)", [])?;
        let gone: Vec<i64> = {
            let mut st = tx.prepare_cached(
                "SELECT l.id, l.born, (SELECT b.since FROM labels_bare b WHERE b.label = l.id), EXISTS (SELECT 1 FROM record_labels t WHERE t.label = l.id)
                     FROM labels l WHERE l.merged_into IS NULL ORDER BY l.id",
            )?;
            let all: Vec<(i64, i64, Option<i64>, bool)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
            all.into_iter().filter(|&(l, born, since, tied)| cratarr_domain::label::forgotten(born, since, tied, protected.contains(&l), now)).map(|(l, ..)| l).collect()
        };
        for &label in &gone {
            let subject = ids::label(label);
            tx.prepare_cached("DELETE FROM \"references\" WHERE subject = ?1")?.execute([&subject])?;
            for table in ["label_rows", "label_reads", "labels_bare", "label_said"] {
                tx.prepare_cached(&format!("DELETE FROM {table} WHERE label = ?1"))?.execute([label])?;
            }
            tx.prepare_cached("DELETE FROM labels WHERE id = ?1")?.execute([label])?;
            {
                // SE2: the tombstone is the catalogue's.
                let _catalogue = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
                tx.prepare_cached("INSERT OR REPLACE INTO forgotten (subject, at) VALUES (?1, ?2)")?.execute(params![subject, now])?;
            }
        }
        Ok(gone)
    }

    fn forget_label_rows(&self, tx: &CatalogueTx, now: i64) -> Result<usize> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let gone = tx.execute("DELETE FROM label_rows WHERE at < ?1", [now - labels::ROWS_KEPT])?;
        tx.execute("DELETE FROM label_reads WHERE at < ?1", [now - labels::ROWS_KEPT])?;
        Ok(gone)
    }

    fn forget_quiet(&self, tx: &CatalogueTx, now: i64, protected: &std::collections::BTreeSet<i64>) -> Result<Vec<i64>> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        {
            // SE2: catalogue.meta made as the catalogue, its file's owner.
            let _catalogue = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
            tx.execute("INSERT OR IGNORE INTO meta (key, value) VALUES (?1, ?2)", params![records::RETENTION_FROM, now.to_string()])?;
        }
        // One that cannot be read counts as now: nothing goes by it.
        // SE2: catalogue.meta made as the catalogue, its file's owner.
        let from: String = cratarr_store::catalogue::as_catalogue(|| tx.query_row("SELECT value FROM meta WHERE key = ?1", [records::RETENTION_FROM], |r| r.get(0)))?;
        let from: i64 = from.parse().unwrap_or(now);
        let gone: Vec<i64> = {
            let mut st = tx.prepare_cached(&format!("SELECT n.id FROM records n WHERE {UNKEPT} AND {FORGETTABLE} ORDER BY n.id"))?;
            let all: Vec<i64> = st.query_map(params![from, now - records::KEPT_UNSEEN], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            all.into_iter().filter(|record| !protected.contains(record)).collect()
        };
        // The artists a credit went from here (Z10), noted where it was their last.
        let mut uncredited: std::collections::BTreeSet<i64> = std::collections::BTreeSet::new();
        for &record in &gone {
            uncredited.extend(records::forget_record_in(tx, record, now)?);
        }
        for artist in uncredited {
            tx.prepare_cached(records::LAST_CREDIT_WENT)?.execute(params![artist, now])?;
        }
        tx.execute("DELETE FROM shared_name_records WHERE record NOT IN (SELECT id FROM records)", [])?;
        Ok(gone)
    }

    fn forget_quiet_lists(&self, tx: &CatalogueTx, now: i64, protected: &std::collections::BTreeSet<i64>) -> Result<usize> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let gone: Vec<(i64, String)> = {
            let sql = format!("SELECT k.record, k.source FROM reference_tracks k JOIN records n ON n.id = k.record WHERE {LISTS_FORGETTABLE} AND {UNKEPT}");
            let mut st = tx.prepare_cached(&sql)?;
            let all: Vec<(i64, String)> = st.query_map([now - records::LISTS_KEPT], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
            all.into_iter().filter(|(record, _)| !protected.contains(record)).collect()
        };
        for (record, source) in &gone {
            tx.prepare_cached("DELETE FROM reference_tracks WHERE record = ?1 AND source = ?2")?.execute(params![record, source])?;
        }
        // Those found by names with them: found again where one is wanted.
        tx.execute(&format!("DELETE FROM lists_by_name WHERE record IN (SELECT k.record FROM lists_by_name k JOIN records n ON n.id = k.record WHERE {LISTS_FORGETTABLE})"), [now - records::LISTS_KEPT])?;
        Ok(gone.len())
    }

    fn forget_quiet_artists(&self, tx: &CatalogueTx, now: i64, protected: &std::collections::BTreeSet<i64>) -> Result<Vec<i64>> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        // When the last credit went of one credited again means nothing: let go of (Z10).
        tx.execute("DELETE FROM artists_bare WHERE artist IN (SELECT artist FROM record_artists)", [])?;
        let gone: Vec<i64> = {
            let mut st = tx.prepare_cached(records::ARTISTS_FORGETTABLE)?;
            let all: Vec<i64> = st.query_map([now - records::ARTIST_NEW], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            all.into_iter().filter(|artist| !protected.contains(artist)).collect()
        };
        records::forget_artists_in(tx, &gone, now)?;
        Ok(gone)
    }
}

#[cfg(any(test, feature = "test-utils"))]
mod tests;

/// Test support of the trait's sources, beside their tests: as each source named its own.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    pub use super::tests::credits_testing::*;
    pub use super::tests::labels_testing::*;
    pub use super::tests::catalogue_testing::*;
    pub use super::tests::records_testing::*;
    pub use super::tests::bandcamp_testing::*;
}
