//! Records' handle (0115 point 2): what the top hands Records as it builds it, the hooks Records' code calls in place of the
//! server's (OWN-1 S6).

use std::sync::Arc;

use cratarr_core::serve::notices::Notices;
use crate::serve::services::{HeardRead, Learn, Protected};

/// Records' handle: made by the top with Cratarr's own library and handed down to Records' code, which calls its hooks here, never
/// on the server.
pub struct DiscographyDb {
    notices: Arc<dyn Notices>,
    heard: Arc<dyn HeardRead>,
    learn: Arc<dyn Learn>,
    protected: Arc<dyn Protected>,
    outside: Arc<cratarr_outside::app::outside::Outside>,
}

impl DiscographyDb {
    /// A handle on the hooks the top made: what the library's changes are told to, how what was heard is read, where what a
    /// read taught is written, what keeps a record not had, and the outside services its questions go by.
    pub fn new(notices: Arc<dyn Notices>, heard: Arc<dyn HeardRead>, learn: Arc<dyn Learn>, protected: Arc<dyn Protected>, outside: Arc<cratarr_outside::app::outside::Outside>) -> Self {
        Self { notices, heard, learn, protected, outside }
    }

    /// What the library's changes are told to (core's `Notices`): the top's, the one Cratarr's own library tells its own to.
    pub fn notices(&self) -> &Arc<dyn Notices> {
        &self.notices
    }

    /// What hearing `album`'s copies found, the last heard, from the user data `ud` it is kept in: read as the top's reader
    /// (Requests') reads it. Blocking.
    pub fn heard(&self, ud: &cratarr_store::userdata::UserData, album: &str) -> anyhow::Result<Option<cratarr_domain::intake_heard::Heard>> {
        self.heard.heard(ud, album)
    }

    /// Where what a read taught is written (OWN-1 records row 20): the top's, handed to Records' judging beside its reader.
    pub fn learn(&self) -> &Arc<dyn Learn> {
        &self.learn
    }

    /// The records nothing may forget (`Protected`), as the top gathers them. Blocking.
    pub fn protected_records(&self) -> anyhow::Result<std::collections::BTreeSet<i64>> {
        self.protected.protected_records()
    }

    /// Why more records than `protected_records` may have to be kept (`Protected::protects_more`); none: those are all. Blocking.
    pub fn protects_more(&self) -> Option<&'static str> {
        self.protected.protects_more()
    }

    /// `protected_records`, where those are all there is to keep; none where more may have to be (`protects_more`). Blocking.
    pub fn all_protected(&self) -> anyhow::Result<Option<std::collections::BTreeSet<i64>>> {
        let kept = self.protected_records()?;
        Ok(self.protects_more().is_none().then_some(kept))
    }

    /// The outside services Records' questions go by (G4's seam; OWN-1 S7): the top's, handed down, never fetched from the server.
    pub fn outside(&self) -> &Arc<cratarr_outside::app::outside::Outside> {
        &self.outside
    }
}
