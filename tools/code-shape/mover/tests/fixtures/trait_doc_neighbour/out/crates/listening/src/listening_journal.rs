//! Listening's methods on the journal, as an extension trait the move made.
use fix_store::journal::Journal;

/// What listening asks of the journal.
pub trait ListeningJournal {
    /// The count, doubled: listening's. Not by a word, nor is its label:
    ///
    /// ```compile_fail
    /// # use fix_listening::listening_journal::ListeningJournal;
    /// fn by_a_word(j: &fix_store::journal::Journal) {
    ///     let _ = j.weight("two");
    /// }
    /// ```
    ///
    /// ```compile_fail
    /// # use fix_listening::listening_journal::ListeningJournal;
    /// fn labelled_by_a_word(j: &fix_store::journal::Journal) {
    ///     let _ = j.label("two");
    /// }
    /// ```
    ///
    /// Its twin compiles:
    ///
    /// ```no_run
    /// # use fix_listening::listening_journal::ListeningJournal;
    /// fn labelled(j: &fix_store::journal::Journal) {
    ///     let _ = j.label();
    /// }
    /// ```
    fn weight(&self) -> u32;

    /// The name, or none: listening's.
    fn label(&self) -> &str;
}

impl ListeningJournal for Journal {
    fn weight(&self) -> u32 {
        self.count * 2
    }

    fn label(&self) -> &str {
        &self.name
    }
}
