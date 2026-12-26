//! A record's facts with no home (SCENARIOS-DC1 FA15; DOMAIN-CORE §10; RECONCILE X6): one row per record, fact and source, the
//! year by source first. Each source's value is kept, whatever another says or whether that source is switched on now: what a
//! fact resolves to is `resolve()`'s (VR01, DC1a). The hand's stay in the user data's `record_overrides`, read as the hand's;
//! tracklists stay on `reference_tracks`. A write here owes its record to the change log (`record_log`, LV1).

pub(super) const SCHEMA: &str = "
-- FA15: a record's facts with their sources, one row per source and reference (`fact`: `year` first; `source`: musicbrainz,
-- discogs, bandcamp, …; `ref`: the reference it was read for, `<kind>:<value>`, a release's year living on its release (H4), ''
-- for a fact no reference gives; `value` NULL: asked, none found (H3); `at`: when that source said it, epoch seconds).
CREATE TABLE IF NOT EXISTS facts (
  record INTEGER NOT NULL, fact TEXT NOT NULL, source TEXT NOT NULL, ref TEXT NOT NULL DEFAULT '', value TEXT, at INTEGER NOT NULL,
  PRIMARY KEY (record, fact, source, ref)) WITHOUT ROWID;
";

/// Its table's start, as the catalogue file's open steps list it.
pub const OPEN: cratarr_core::db::step::Step = cratarr_core::schema_step!("creating the facts with no home", SCHEMA);
