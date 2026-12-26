//! Crate listening.
use crate::listening_journal::ListeningJournal;
use crate::listening_rows::ListeningRows;

pub mod listening_journal;
pub mod listening_rows;
/// The journal's weight, and a name's length.
pub fn run(j: &fix_store::journal::Journal, rows: &fix_store::journal::Rows<'_>) -> u32 {
    j.weight() + rows.length()
}
