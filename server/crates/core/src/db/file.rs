//! A store's file by which file it is, and the write transaction on it (S11, 0.20; the owner, 2026-12-17, by question). Every
//! write function takes its file's transaction from its caller, typed by the file, so a function handed another file's does
//! not compile (Rust API Guidelines, C-NEWTYPE); the top opens one per file it writes and commits it, the parts never commit
//! (Fowler, *Unit of Work*; Percival and Gregory, *Architecture Patterns with Python*, chapter 6). One per file: SQLite in WAL
//! mode commits each file atomically on its own, never several as a set (sqlite.org, *ATTACH* section 2, *Write-Ahead Logging*
//! section 1), so a write over two files is two transactions, ordered by the run journal.
//!
//! [`File`] holds the store and reads through it as before ([`Store`]'s reads, by `Deref`); its writes hand `f` a [`Tx`] of
//! its own kind, which reads and writes as rusqlite's transaction (by `Deref`), so a body written for a `&Transaction` is
//! unchanged. A helper inside an owner may still take `&Connection`: the kind is checked where a function is reached from
//! another, its signature.
//!
//! A catalogue function handed the catalogue's transaction compiles; the same handed the user data's does not:
//!
//! ```
//! use cratarr_core::db::file::{CatalogueFile, CatalogueTx};
//! fn keep(_tx: &CatalogueTx) -> anyhow::Result<()> { Ok(()) }
//! fn right(catalogue: &CatalogueFile) -> anyhow::Result<()> {
//!     catalogue.write_blocking(|tx| keep(tx))
//! }
//! ```
//!
//! ```compile_fail
//! use cratarr_core::db::file::{CatalogueTx, UserdataFile};
//! fn keep(_tx: &CatalogueTx) -> anyhow::Result<()> { Ok(()) }
//! fn wrong(userdata: &UserdataFile) -> anyhow::Result<()> {
//!     userdata.write_blocking(|tx| keep(tx))
//! }
//! ```

use std::marker::PhantomData;
use std::ops::Deref;
use std::sync::Arc;

use anyhow::{Result, ensure};
use cratarr_domain::store::StoreName;
use rusqlite::{Connection, Transaction};

use super::store::AfterCommit;
use super::{Owned, Owns, Store};

/// Which file a [`File`] and its [`Tx`] are: one type per SQLite file, named as [`StoreName`] names it.
pub trait Kind: Send + Sync + 'static {
    /// The file it is.
    const NAME: StoreName;
}

/// The files' kinds, one type each.
pub mod kind {
    use super::{Kind, StoreName};

    macro_rules! kinds {
        ($($(#[$doc:meta])* $name:ident),* $(,)?) => {$(
            $(#[$doc])*
            #[derive(Debug, Clone, Copy)]
            pub enum $name {}
            impl Kind for $name {
                const NAME: StoreName = StoreName::$name;
            }
        )*};
    }

    kinds! {
        /// The catalogue's file.
        Catalogue,
        /// The library's file.
        Library,
        /// The user data's file.
        Userdata,
        /// The sessions' file.
        Sessions,
        /// The journal's file.
        Journal,
        /// The diagnostics' file.
        Diagnostics,
        /// The artist information's file.
        ArtistInfo,
        /// The playlist sync's file.
        PlaylistSync,
        /// Spotify's file.
        Spotify,
        /// The visuals' signals, the catalogue's second file.
        Signals,
    }
}

/// A write transaction on the file of kind `K`: what a write function takes from its caller. It reads and writes as rusqlite's
/// transaction; committed by the one who opened it ([`File::write_blocking`]), never by a function it is handed to.
pub struct Tx<'t, K: Kind> {
    tx: &'t Transaction<'t>,
    after: &'t AfterCommit,
    kind: PhantomData<K>,
}

impl<'t, K: Kind> Tx<'t, K> {
    fn new(tx: &'t Transaction<'t>, after: &'t AfterCommit) -> Self {
        Self { tx, after, kind: PhantomData }
    }

    /// `f` to run once this transaction has committed, after the work asked before it, the writer given back; never when it
    /// fails or is rolled back ([`AfterCommit`]). What a write function does outside the file that must follow its rows (as
    /// telling the readers they changed) goes here, so the top that opened the transaction, whatever else it joins in it,
    /// commits first.
    pub fn after_commit(&self, f: impl FnOnce() + Send + 'static) {
        self.after.push(Box::new(f));
    }
}

impl<'t, K: Kind> Deref for Tx<'t, K> {
    type Target = Transaction<'t>;

    fn deref(&self) -> &Transaction<'t> {
        self.tx
    }
}

/// The store of the file of kind `K`. Its reads are the store's; its writes hand on a [`Tx`] of its kind.
pub struct File<K: Kind> {
    store: Store,
    kind: PhantomData<K>,
}

impl<K: Kind> File<K> {
    /// `store` as the file of kind `K`; refused when it is another file.
    pub fn new(store: Store) -> Result<Self> {
        ensure!(store.name() == K::NAME, "the {} file opened as the {}", store.name().as_str(), K::NAME.as_str());
        Ok(Self { store, kind: PhantomData })
    }

    /// The store, untyped: for what takes a store whatever its file (its open steps, the runner's turns, a test's fence).
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// `f` in one transaction on this file, committed when it returns `Ok` ([`Store::write_blocking`]).
    #[track_caller]
    pub fn write_blocking<R>(&self, f: impl FnOnce(&Tx<'_, K>) -> Result<R>) -> Result<R> {
        self.store.write_blocking(|tx| f(&Tx::new(tx, self.store.after())))
    }

    /// [`File::write_blocking`] only if the writer is free now ([`Store::try_write_blocking`]).
    #[track_caller]
    pub fn try_write_blocking<R>(&self, f: impl FnOnce(&Tx<'_, K>) -> Result<R>) -> Option<Result<R>> {
        self.store.try_write_blocking(|tx| f(&Tx::new(tx, self.store.after())))
    }

    /// One step of a change that crosses a boundary, with its receipt ([`Store::write_step`]).
    #[track_caller]
    pub fn write_step<R>(&self, change: i64, place: i64, f: impl FnOnce(&Tx<'_, K>) -> Result<R>) -> Result<Option<R>> {
        self.store.write_step(change, place, |tx| f(&Tx::new(tx, self.store.after())))
    }

    /// A job's long write in bounded turns ([`Store::write_in_turns`]).
    #[track_caller]
    pub fn write_in_turns(&self, job: &crate::run::job::Job, mut unit: impl FnMut(&Tx<'_, K>) -> Result<bool>) -> Result<super::Turns> {
        self.store.write_in_turns(job, |tx| unit(&Tx::new(tx, self.store.after())))
    }

    /// `f` in a transaction rolled back whatever it returns ([`Store::dry_run_blocking`]).
    pub fn dry_run_blocking<R>(&self, f: impl FnOnce(&Tx<'_, K>) -> Result<R>) -> Result<R> {
        self.store.dry_run_blocking(|tx| f(&Tx::new(tx, self.store.after())))
    }
}

impl<K: Kind> File<K> {
    /// This file as owner `O` reaches it ([`Store::owned`]): its statements made as `O`, its writes typed as this file's.
    pub fn owned<O: Owns>(&self) -> OwnedFile<'_, O, K> {
        OwnedFile { owned: self.store.owned::<O>(), after: self.store.after(), kind: PhantomData }
    }

    /// [`File::write_blocking`], on the blocking pool.
    pub async fn write<R: Send + 'static>(self: &Arc<Self>, f: impl FnOnce(&Tx<'_, K>) -> Result<R> + Send + 'static) -> Result<R> {
        let me = self.clone();
        crate::run::spawn_blocking(move || me.write_blocking(f)).await?
    }
}

impl<K: Kind> Deref for File<K> {
    type Target = Store;

    fn deref(&self) -> &Store {
        &self.store
    }
}

/// The file of kind `K` as owner `O` reaches it ([`Owned`]): its reads and writes made as `O`, its writes handing on a [`Tx`]
/// of its kind.
pub struct OwnedFile<'f, O: Owns, K: Kind> {
    owned: Owned<'f, O>,
    after: &'f AfterCommit,
    kind: PhantomData<K>,
}

impl<O: Owns, K: Kind> OwnedFile<'_, O, K> {
    /// [`Owned::read_blocking`].
    #[track_caller]
    pub fn read_blocking<R>(&self, what: &'static str, f: impl FnOnce(&Connection) -> Result<R>) -> Result<R> {
        self.owned.read_blocking(what, f)
    }

    /// [`Owned::read_or_default`].
    #[track_caller]
    pub fn read_or_default<R: Default>(&self, what: &'static str, f: impl FnOnce(&Connection) -> R) -> R {
        self.owned.read_or_default(what, f)
    }

    /// [`File::write_blocking`], made as `O`.
    #[track_caller]
    pub fn write_blocking<R>(&self, f: impl FnOnce(&Tx<'_, K>) -> Result<R>) -> Result<R> {
        self.owned.write_blocking(|tx| f(&Tx::new(tx, self.after)))
    }

    /// [`File::try_write_blocking`], made as `O`.
    #[track_caller]
    pub fn try_write_blocking<R>(&self, f: impl FnOnce(&Tx<'_, K>) -> Result<R>) -> Option<Result<R>> {
        self.owned.try_write_blocking(|tx| f(&Tx::new(tx, self.after)))
    }

    /// [`File::write_step`], made as `O`.
    #[track_caller]
    pub fn write_step<R>(&self, change: i64, place: i64, f: impl FnOnce(&Tx<'_, K>) -> Result<R>) -> Result<Option<R>> {
        self.owned.write_step(change, place, |tx| f(&Tx::new(tx, self.after)))
    }

    /// [`File::write_in_turns`], made as `O`.
    #[track_caller]
    pub fn write_in_turns(&self, job: &crate::run::job::Job, mut unit: impl FnMut(&Tx<'_, K>) -> Result<bool>) -> Result<super::Turns> {
        self.owned.write_in_turns(job, |tx| unit(&Tx::new(tx, self.after)))
    }
}

/// The catalogue's file.
pub type CatalogueFile = File<kind::Catalogue>;
/// The library's file.
pub type LibraryFile = File<kind::Library>;
/// The user data's file.
pub type UserdataFile = File<kind::Userdata>;
/// The sessions' file.
pub type SessionsFile = File<kind::Sessions>;
/// The journal's file.
pub type JournalFile = File<kind::Journal>;
/// The diagnostics' file.
pub type DiagnosticsFile = File<kind::Diagnostics>;
/// The artist information's file.
pub type ArtistInfoFile = File<kind::ArtistInfo>;
/// The playlist sync's file.
pub type PlaylistSyncFile = File<kind::PlaylistSync>;
/// Spotify's file.
pub type SpotifyFile = File<kind::Spotify>;
/// The visuals' signals' file.
pub type SignalsFile = File<kind::Signals>;

/// A write transaction on the catalogue's file.
pub type CatalogueTx<'t> = Tx<'t, kind::Catalogue>;
/// A write transaction on the library's file.
pub type LibraryTx<'t> = Tx<'t, kind::Library>;
/// A write transaction on the user data's file.
pub type UserdataTx<'t> = Tx<'t, kind::Userdata>;
/// A write transaction on the sessions' file.
pub type SessionsTx<'t> = Tx<'t, kind::Sessions>;
/// A write transaction on the journal's file.
pub type JournalTx<'t> = Tx<'t, kind::Journal>;
/// A write transaction on the diagnostics' file.
pub type DiagnosticsTx<'t> = Tx<'t, kind::Diagnostics>;
/// A write transaction on the artist information's file.
pub type ArtistInfoTx<'t> = Tx<'t, kind::ArtistInfo>;
/// A write transaction on the playlist sync's file.
pub type PlaylistSyncTx<'t> = Tx<'t, kind::PlaylistSync>;
/// A write transaction on Spotify's file.
pub type SpotifyTx<'t> = Tx<'t, kind::Spotify>;
/// A write transaction on the visuals' signals' file.
pub type SignalsTx<'t> = Tx<'t, kind::Signals>;

#[cfg(test)]
mod tests {
    use super::*;

    fn memory(name: StoreName) -> Store {
        let w = rusqlite::Connection::open_in_memory().unwrap();
        w.execute_batch("CREATE TABLE t (v INTEGER)").unwrap();
        Store::new(name, None, w).unwrap()
    }

    /// A file opened as another is refused: the kind is the file's, checked once where it opens.
    #[test]
    fn a_file_is_opened_only_as_the_file_it_is() {
        assert!(CatalogueFile::new(memory(StoreName::Catalogue)).is_ok());
        let wrong = UserdataFile::new(memory(StoreName::Catalogue)).err().expect("refused");
        assert!(wrong.to_string().contains("opened as the"), "{wrong}");
    }

    /// The typed write is the store's: committed on `Ok`, nothing kept on an error, and two functions handed the one
    /// transaction write as one.
    #[test]
    fn two_functions_handed_one_transaction_commit_together_or_not_at_all() {
        fn one(tx: &CatalogueTx, v: i64) -> Result<()> {
            tx.execute("INSERT INTO t (v) VALUES (?1)", [v])?;
            Ok(())
        }
        let file = CatalogueFile::new(memory(StoreName::Catalogue)).unwrap();
        file.write_blocking(|tx| {
            one(tx, 1)?;
            one(tx, 2)
        })
        .unwrap();
        let failed: Result<()> = file.write_blocking(|tx| {
            one(tx, 3)?;
            anyhow::bail!("the second part failed")
        });
        assert!(failed.is_err());
        let kept: Vec<i64> = file.read_blocking("test", |c| Ok(c.prepare("SELECT v FROM t ORDER BY v")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)).unwrap();
        assert_eq!(kept, [1, 2], "the first two together, the third with its failed part never");
    }

    /// What `what` saw as it ran: the rows, if the writer was free (it asks for it), or that the writer was held.
    fn told(file: &Arc<CatalogueFile>, seen: &Arc<std::sync::Mutex<Vec<String>>>, what: &'static str) -> impl FnOnce() + Send + 'static {
        let (file, seen) = (file.clone(), seen.clone());
        move || {
            let rows = file.try_write_blocking(|tx| Ok(tx.query_row("SELECT count(*) FROM t", [], |r| r.get::<_, i64>(0))?));
            let said = match rows {
                Some(Ok(n)) => format!("{what} after {n} rows"),
                Some(Err(e)) => format!("{what}: {e:#}"),
                None => format!("{what} with the writer held"),
            };
            seen.lock().unwrap().push(said);
        }
    }

    /// What a write asks through its transaction runs once it has committed, in the order asked, the writer given back (so
    /// work that writes again waits for no one); never for a write that failed or a dry run, and never carried into the next
    /// write. A write in turns runs each turn's after that turn's commit.
    #[test]
    fn work_asked_of_a_transaction_runs_once_it_has_committed() {
        let file = Arc::new(CatalogueFile::new(memory(StoreName::Catalogue)).unwrap());
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let taken = || std::mem::take(&mut *seen.lock().unwrap());
        file.write_blocking(|tx| {
            tx.execute("INSERT INTO t (v) VALUES (1)", [])?;
            tx.after_commit(told(&file, &seen, "first"));
            tx.execute("INSERT INTO t (v) VALUES (2)", [])?;
            tx.after_commit(told(&file, &seen, "second"));
            assert!(seen.lock().unwrap().is_empty(), "nothing runs before the commit");
            Ok(())
        })
        .unwrap();
        assert_eq!(taken(), ["first after 2 rows", "second after 2 rows"]);

        let failed: Result<()> = file.write_blocking(|tx| {
            tx.execute("INSERT INTO t (v) VALUES (3)", [])?;
            tx.after_commit(told(&file, &seen, "failed"));
            anyhow::bail!("its second part failed")
        });
        assert!(failed.is_err());
        file.dry_run_blocking(|tx| {
            tx.execute("INSERT INTO t (v) VALUES (4)", [])?;
            tx.after_commit(told(&file, &seen, "dry"));
            Ok(())
        })
        .unwrap();
        file.write_blocking(|tx| {
            tx.execute("INSERT INTO t (v) VALUES (5)", [])?;
            tx.after_commit(told(&file, &seen, "next"));
            Ok(())
        })
        .unwrap();
        assert_eq!(taken(), ["next after 3 rows"], "the failed write's work and the dry run's never ran");

        let mut left = 2;
        file.write_in_turns(&crate::run::job::Job::for_tests(), |tx| {
            tx.execute("INSERT INTO t (v) VALUES (6)", [])?;
            tx.after_commit(told(&file, &seen, "turn"));
            left -= 1;
            Ok(left > 0)
        })
        .unwrap();
        assert_eq!(taken(), ["turn after 5 rows", "turn after 5 rows"]);
    }
}
