//! Crate listening.
use crate::listening_journal::ListeningJournal;

pub mod listening_journal;
pub mod view;
/// The weight of a journal.
pub fn run(j: &fix_store::journal::Journal) -> u32 {
    j.weight(&crate::view::View { width: 2 })
}
