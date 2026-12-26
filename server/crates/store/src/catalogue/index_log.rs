//! The library's change log for devices (SCENARIOS-S3 SE2): the catalogue's, in `cratarr_catalogue::index_log`; here the
//! catalogue's methods that read and write it on its file.

use super::Catalogue;

impl Catalogue {
    /// Tests elsewhere: the crates' facts read again at the next asking. With no server behind them a build does not tell them.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn facts_forgotten_for_tests(&self) {
        *self.facts.lock().unwrap() = None;
    }
}
