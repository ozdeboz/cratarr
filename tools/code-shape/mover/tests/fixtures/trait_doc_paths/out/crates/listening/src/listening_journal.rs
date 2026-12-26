//! Listening's methods on the journal, as an extension trait the move made.
use fix_store::journal::Journal;

/// What listening asks of the journal.
pub trait ListeningJournal {
    /// The count in a view: listening's. Never without the view:
    ///
    /// ```compile_fail
    /// # use fix_listening::listening_journal::ListeningJournal;
    /// fn blind(j: &fix_store::journal::Journal, _: &fix_listening::view::View) {
    ///     let _ = j.weight();
    /// }
    /// ```
    ///
    /// Its twin compiles:
    ///
    /// ```no_run
    /// # use fix_listening::listening_journal::ListeningJournal;
    /// fn seen(j: &fix_store::journal::Journal, view: &fix_listening::view::View) {
    ///     let _ = j.weight(view);
    /// }
    /// ```
    fn weight(&self, view: &crate::view::View) -> u32;
}

impl ListeningJournal for Journal {
    fn weight(&self, view: &crate::view::View) -> u32 {
        self.count * view.width
    }
}
