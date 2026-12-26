//! The journal.

/// The journal: a count and a name.
pub struct Journal {
    pub count: u32,
    pub name: String,
}

impl Journal {
    /// The count, doubled: listening's. Not by a word, nor is its label:
    ///
    /// ```compile_fail
    /// fn by_a_word(j: &fix_store::journal::Journal) {
    ///     let _ = j.weight("two");
    /// }
    /// ```
    ///
    /// ```compile_fail
    /// fn labelled_by_a_word(j: &fix_store::journal::Journal) {
    ///     let _ = j.label("two");
    /// }
    /// ```
    ///
    /// Its twin compiles:
    ///
    /// ```no_run
    /// fn labelled(j: &fix_store::journal::Journal) {
    ///     let _ = j.label();
    /// }
    /// ```
    pub fn weight(&self) -> u32 {
        self.count * 2
    }

    /// The name, or none: listening's.
    pub fn label(&self) -> &str {
        &self.name
    }
}
