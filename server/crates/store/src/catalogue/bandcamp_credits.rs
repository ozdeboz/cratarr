//! A Bandcamp album page's artist on MusicBrainz, by the page (SCENARIOS-BCA BCA.4): the credit's name it was asked by, the
//! lookup's outcome as its asker writes it (`cratarr_records::app::bandcamp_credit`), and when. Never the catalogue's artists: an
//! artist is made only when someone opens them (C57).

pub(super) const SCHEMA: &str = "
-- BCA.4: a Bandcamp album page (its normal form, `bandcamp_pages::key`), the credit's name its artist was looked up by, the
-- lookup's outcome as its asker writes it, and when (`at`, epoch seconds).
CREATE TABLE IF NOT EXISTS bandcamp_credits (page TEXT PRIMARY KEY, credit TEXT NOT NULL, outcome TEXT NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;
";

/// Its table's start, as the catalogue file's open steps list it.
pub const OPEN: cratarr_core::db::step::Step = cratarr_core::schema_step!("creating the Bandcamp pages' artists", SCHEMA);
