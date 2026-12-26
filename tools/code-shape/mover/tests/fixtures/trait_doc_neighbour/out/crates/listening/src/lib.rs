//! Crate listening.
use crate::listening_journal::ListeningJournal;

pub mod listening_journal;
/// The journal's weight.
pub fn run(j: &fix_store::journal::Journal) -> u32 {
    j.weight()
}
