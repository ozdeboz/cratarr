//! Who is told what the change log just took, kept with the library it is of (decision 0115 point 7): the records, the artists and
//! the labels a view shows that changed, each told to every page. What is owed to the log is moved into it by who writes both.

use std::sync::Arc;

use tokio::sync::broadcast::{Receiver, Sender, channel};

/// Records a view shows changed (LV3), as the change log has them now: the rev they were logged at, and each record's id with what
/// it is now (`changed`, `merged` with the record it went `into`, or `forgotten`). The live channel tells every page (app/events.rs
/// `changed`); what one account alone sees is no record row (its hearts are its favourites'). An artist's and a label's row alike.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RecordsChanged {
    pub rev: i64,
    pub ids: Vec<RecordChanged>,
}

/// One record in `RecordsChanged`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RecordChanged {
    pub id: String,
    pub op: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub into: Option<String>,
}

/// The changes of one library, told since it opened.
pub struct Changes {
    records: Sender<Arc<RecordsChanged>>,
    artists: Sender<Arc<RecordsChanged>>,
    labels: Sender<Arc<RecordsChanged>>,
}

impl Changes {
    pub(super) fn opened() -> Self {
        Changes { records: channel(16).0, artists: channel(16).0, labels: channel(16).0 }
    }

    /// Records the change log took at one rev, told to every page.
    pub fn tell_records(&self, changed: RecordsChanged) {
        let _ = self.records.send(Arc::new(changed));
    }

    /// Artists the change log took at one rev, told to every page (LVA.2): an artist row is everyone's.
    pub fn tell_artists(&self, changed: RecordsChanged) {
        let _ = self.artists.send(Arc::new(changed));
    }

    /// Labels the change log took at one rev, told to every page (LVA.3's label row): a label row is everyone's; a page re-keys a
    /// merged one's panel and history.
    pub fn tell_labels(&self, changed: RecordsChanged) {
        let _ = self.labels.send(Arc::new(changed));
    }

    /// Every record a view shows that changes from now on, as the change log has it (LV3).
    pub fn subscribe_records(&self) -> Receiver<Arc<RecordsChanged>> {
        self.records.subscribe()
    }

    /// Every artist a view shows that changes from now on, as the change log has it (LVA.2): `changed`, `merged` with the artist it
    /// went `into`, or `forgotten`.
    pub fn subscribe_artists(&self) -> Receiver<Arc<RecordsChanged>> {
        self.artists.subscribe()
    }

    /// Every label a view shows that changes from now on, as the change log has it (LVA.1's label twin, LVA.3's label row): `changed`,
    /// `merged` with the label it went `into` (MATCH.8 (e)), or `forgotten`.
    pub fn subscribe_labels(&self) -> Receiver<Arc<RecordsChanged>> {
        self.labels.subscribe()
    }
}
