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

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_runner::When;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use std::time::Duration;

    const EVERY: Duration = Duration::from_secs(60);

    /// The reader of a server of its own, which lives as long as this does.
    fn reader() -> RecordReader {
        RecordReader {
            library: Arc::new(cratarr_index::serve::library::Library::open(None).unwrap()),
            catalogue: Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap()),
            userdata: Arc::new(cratarr_store::userdata::UserData::open(None).unwrap()),
            outside: cratarr_outside::app::outside::Outside::for_tests(),
        }
    }

    /// Past the schedule's next round, and what it began run.
    async fn a_round_on() {
        tokio::time::sleep(EVERY + Duration::from_secs(1)).await;
        for _ in 0..100 {
            tokio::task::yield_now().await;
        }
    }

    /// G2.2: a round holds its reader weakly. While its server is there it asks what is due; once that is gone, nothing is asked: the
    /// schedule, which is the process's, never keeps a server that was let go.
    #[tokio::test(start_paused = true)]
    async fn a_round_whose_server_is_gone_is_due_nothing() {
        let (held, asked) = (reader(), Arc::new(AtomicUsize::new(0)));
        let (left, counted) = (held.weak(), asked.clone());
        let due = move |_: RecordReader| {
            counted.fetch_add(1, SeqCst);
            async { None::<(String, ())> }
        };
        held.every("offline", When::every(EVERY), due, |_, (), _| async { Ok(()) }).unwrap();
        a_round_on().await;
        assert_eq!(asked.load(SeqCst), 1, "its server there: asked");
        drop(held);
        assert!(left.upgrade().is_none(), "nothing keeps the server");
        a_round_on().await;
        assert_eq!(asked.load(SeqCst), 1, "its server gone: nothing asked");
    }

    /// The server gone between what is due and its work: the work never begins, and its job says why.
    #[tokio::test(start_paused = true)]
    async fn a_server_gone_before_its_rounds_work_ends_it_saying_so() {
        let (held, worked) = (reader(), Arc::new(AtomicUsize::new(0)));
        let last = Mutex::new(Some(held.clone()));
        let due = move |asked_by: RecordReader| {
            drop((asked_by, last.lock().unwrap().take()));
            async { Some(("gone".to_string(), ())) }
        };
        let counted = worked.clone();
        let work = move |_: RecordReader, (), _: Arc<cratarr_runner::Running>| {
            counted.fetch_add(1, SeqCst);
            async { Ok(()) }
        };
        held.every("directory", When::every(EVERY), due, work).unwrap();
        drop(held);
        a_round_on().await;
        let job = cratarr_runner::runner().follow("directory", "gone", "").expect("the round's job");
        assert_eq!((worked.load(SeqCst), job.error.as_deref()), (0, Some("The server is stopping.")));
    }
}
