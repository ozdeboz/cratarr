//! Records' handle (0115 point 2): what the top hands Records as it builds it, the hooks Records' code calls in place of the
//! server's (OWN-1 S6). Made here until the move: its crate, `discography`, is below the store until then, and it moves there
//! with its ports.


/// The tests' handles (test-utils for the crates above).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use std::sync::Arc;

    use cratarr_served::serve::Serve;

    /// A test's Records' handle for `served`: the library's changes told to the server itself, a hearer that has heard nothing and a
    /// learner that learns nothing (the top wires the real ones), what keeps a record as the top gathers it, with a list of its own
    /// read from the same file, and its questions by its server's outside services (a test's fake among them).
    pub fn of(served: &Arc<Serve>) -> Arc<cratarr_discography::app::discography_db::DiscographyDb> {
        with_list(served, cratarr_requests::app::soulseek_list::SoulseekList::of(&served.outside, &served.data_dir))
    }

    /// [`of`], what keeps a record read from `list`, one the test made.
    pub fn with_list(served: &Arc<Serve>, list: Arc<cratarr_requests::app::soulseek_list::SoulseekList>) -> Arc<cratarr_discography::app::discography_db::DiscographyDb> {
        let notices = Arc::new(crate::app::app_serve::ToBuilder::of_server(served));
        let protected = crate::app::retention::Kept::of(served, list);
        Arc::new(cratarr_discography::app::discography_db::DiscographyDb::new(notices, Arc::new(HeardNothing), Arc::new(LearnsNothing), protected, served.outside.clone()))
    }

    /// What was heard of an album, nothing: a test's handle lies below the top, where the real one is wired (`HeardOfRecords`).
    struct HeardNothing;

    impl cratarr_discography::serve::services::HeardRead for HeardNothing {
        fn heard(&self, _: &cratarr_store::userdata::UserData, _: &str) -> anyhow::Result<Option<cratarr_domain::intake_heard::Heard>> {
            Ok(None)
        }
    }

    /// What a read taught, learned nowhere: a test's handle lies below the top, where the real learner is wired (OWN-1 S7).
    struct LearnsNothing;

    impl cratarr_discography::serve::services::Learn for LearnsNothing {
        fn taught(&self, _: &cratarr_store::catalogue::Catalogue, _: &cratarr_discography::serve::services::Taught) -> anyhow::Result<()> {
            Ok(())
        }
    }
}
