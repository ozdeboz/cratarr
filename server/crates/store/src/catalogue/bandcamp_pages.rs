//! A Bandcamp album page's own count, by the page (CN4): how many of its tracks Bandcamp lets be heard, as its last read said.
//! Written by the one album reader (`cratarr_outside::bandcamp::Bandcamp::album`); read by every view that offers the page's
//! preview (`cratarr_outside::bandcamp::shown_all`) and by a record's Play row. A page never read is unknown: its preview stays.

pub(super) const SCHEMA: &str = "
-- CN4: a Bandcamp album page (its normal form, `bandcamp_pages::key`) and how many of its tracks Bandcamp let be heard at its
-- last read (`at`, epoch seconds).
CREATE TABLE IF NOT EXISTS bandcamp_pages (page TEXT PRIMARY KEY, streamable INTEGER NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;
";

/// Its table's start, as the catalogue file's open steps list it.
pub const OPEN: cratarr_core::db::step::Step = cratarr_core::schema_step!("creating the Bandcamp pages' counts", SCHEMA);
