//! What a read of a record's sources needs, held as one.

use std::sync::{Arc, Weak};

/// What reading a record's sources needs of its server: what is had (the library), what is known (the catalogue), whose keys ask
/// (the user data) and whose turns and clients the questions go by (the outside services). Held together by whoever opened them and
/// handed on as one.
#[derive(Clone)]
pub struct RecordReader {
    pub library: Arc<cratarr_index::serve::library::Library>,
    pub catalogue: Arc<cratarr_store::catalogue::Catalogue>,
    pub userdata: Arc<cratarr_store::userdata::UserData>,
    pub outside: Arc<cratarr_outside::app::outside::Outside>,
}

/// A `RecordReader` held without keeping its server: what a schedule of the process's runner holds (G2.2).
#[derive(Clone)]
pub struct WeakRecordReader {
    library: Weak<cratarr_index::serve::library::Library>,
    catalogue: Weak<cratarr_store::catalogue::Catalogue>,
    userdata: Weak<cratarr_store::userdata::UserData>,
    outside: Weak<cratarr_outside::app::outside::Outside>,
}

impl RecordReader {
    pub fn weak(&self) -> WeakRecordReader {
        WeakRecordReader {
            library: Arc::downgrade(&self.library),
            catalogue: Arc::downgrade(&self.catalogue),
            userdata: Arc::downgrade(&self.userdata),
            outside: Arc::downgrade(&self.outside),
        }
    }

    /// A schedule of the process's runner that reads by this (`Runner::every_with`), `due` and `work` each handed it. Held weakly
    /// (G2.2): the runner is the process's until G2.1, and once this one's server is gone (a stop, a test's end) nothing is due.
    pub fn every<D, DF, W, WF, T>(&self, kind: &str, when: cratarr_runner::When, due: D, work: W) -> Result<(), String>
    where
        D: Fn(RecordReader) -> DF + Send + Sync + 'static,
        DF: Future<Output = Option<(String, T)>> + Send + 'static,
        W: Fn(RecordReader, T, Arc<cratarr_runner::Running>) -> WF + Send + Sync + 'static,
        WF: Future<Output = anyhow::Result<()>> + Send + 'static,
        T: Send + 'static,
    {
        let (looked, held) = (self.weak(), self.weak());
        let due = move || {
            let asked = looked.upgrade().map(&due);
            async move { asked?.await }
        };
        let work = move |item: T, job: Arc<cratarr_runner::Running>| {
            let begun = held.upgrade().map(|reader| work(reader, item, job));
            async move { begun.ok_or_else(|| anyhow::anyhow!("The server is stopping."))?.await }
        };
        cratarr_runner::runner().every_with(kind, when, due, work)
    }
}

impl WeakRecordReader {
    /// The reader, where all it needs is still there; none once any of it is gone (a stop, a test's end).
    pub fn upgrade(&self) -> Option<RecordReader> {
        let (library, catalogue) = (self.library.upgrade()?, self.catalogue.upgrade()?);
        Some(RecordReader { library, catalogue, userdata: self.userdata.upgrade()?, outside: self.outside.upgrade()? })
    }
}
