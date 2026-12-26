//! The journal.

/// The journal: a count.
pub struct Journal {
    pub count: u32,
}

impl Journal {
    /// The count in a view: listening's. Never without the view:
    ///
    /// ```compile_fail
    /// fn blind(j: &fix_store::journal::Journal, _: &fix_store::view::View) {
    ///     let _ = j.weight();
    /// }
    /// ```
    ///
    /// Its twin compiles:
    ///
    /// ```no_run
    /// fn seen(j: &fix_store::journal::Journal, view: &fix_store::view::View) {
    ///     let _ = j.weight(view);
    /// }
    /// ```
    pub fn weight(&self, view: &crate::view::View) -> u32 {
        self.count * view.width
    }
}
