//! Listening's methods on the journal, as an extension trait the move made.
use fix_store::journal::Journal;
use fix_store::journal::Rows;
use crate::listening_rows::ListeningRows;

/// What listening asks of the journal.
pub trait ListeningJournal {
    /// The count, doubled, and its name's length: listening's.
    fn weight(&self) -> u32;
}

impl ListeningJournal for Journal {
    fn weight(&self) -> u32 {
        self.count() * 2 + Rows { name: &self.name }.length()
    }
}
