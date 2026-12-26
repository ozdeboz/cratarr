//! Discography's methods on the user data, as an extension trait the move made.

pub mod overrides;
pub mod works;
use std::collections::HashMap;

use anyhow::Result;
use cratarr_core::db::file::UserdataTx;
use rusqlite::params;
use serde_json::Value;

use cratarr_store::userdata::UserData;
use rusqlite::OptionalExtension;
use cratarr_store::userdata::RELEASE_TYPES_RULE;
use cratarr_store::userdata::words::COMPLETE_RULE;
use std::collections::BTreeMap;
use std::collections::HashSet;

/// A record's facts set by hand.
pub trait UserDataOverrides {
    /// Every record's facts set, by its id.
    fn overrides(&self) -> Result<HashMap<String, overrides::Overrides>>;

    /// One record's facts set.
    fn overrides_of(&self, album: &str) -> Result<overrides::Overrides>;

    /// Sets (or, with none, resets) these facts of these records, as one write. The facts are `check`ed already.
    fn set_overrides(&self, tx: &UserdataTx, albums: &[String], facts: &[(String, Option<Value>)], at: i64) -> Result<()>;

    /// A cheap summary of the facts set (`field` one name, or every one): it changes when any does.
    fn overrides_stamp(&self, field: Option<&str>) -> Result<i64>;

    /// A record's mark (`classical` or `not`), by its id; none takes it away. Kept since 0.13 as the
    /// record's `classical` fact set by hand (`overrides`).
    fn set_classical_mark(&self, tx: &UserdataTx, album: &str, mark: Option<cratarr_domain::record::ClassicalMark>, at: i64) -> Result<()>;

    /// One record's mark.
    fn classical_mark(&self, album: &str) -> Result<Option<cratarr_domain::record::ClassicalMark>>;

    /// The marks, cheaply: a mark counts at once.
    fn marks_stamp(&self) -> Result<i64>;
}

/// A release's type and first year, as looked up.
pub trait UserDataReleaseTypes {
    /// Every release type found (0.9.6), by `mb:<release>` or `dc:<album id>`: (primary, secondary).
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn release_types(&self) -> Result<std::collections::HashMap<String, (Option<String>, Vec<String>)>>;

    /// The keys starting `prefix` not to ask about again: those with a primary type, and those asked since `since`;
    /// without their prefix. Those an older rule found where `RELEASE_TYPES_RULE` changed it (Discogs' before rule 1; every
    /// one of MusicBrainz's before rule 2, which kept a long EP's or single's edition as an album) are asked again, kept
    /// as they are until then.
    fn release_types_asked(&self, prefix: &str, since: i64) -> Result<std::collections::HashSet<String>>;

    /// When `key`'s types were last asked under today's rule (epoch s), and whether a primary type was found; none where never, or
    /// under an older rule (as `release_types_asked` reads it: SCENARIOS-RN2 RN2.2).
    fn release_type_asked(&self, key: &str) -> Result<Option<(i64, bool)>>;

    /// When a release's group's first year was last asked (epoch s), and whether one was found; none where never (SCENARIOS-RN2 RN2.2).
    fn original_year_asked(&self, release: &str) -> Result<Option<(i64, bool)>>;

    /// What was found for these keys (a primary type or none, the secondary ones), as one write.
    fn set_release_types(&self, tx: &UserdataTx, found: &[(String, Option<String>, Vec<String>)], at: i64) -> Result<()>;

    /// Every original year MusicBrainz gave, by the album's MusicBrainz release (0.9.5).
    fn original_years(&self) -> Result<std::collections::HashMap<String, u32>>;

    /// The releases not to ask about again: those with a year, and those asked since `since`.
    fn original_years_asked(&self, since: i64) -> Result<std::collections::HashSet<String>>;

    /// What MusicBrainz answered for these releases (a year, or none), as one write.
    fn set_original_years(&self, tx: &UserdataTx, found: &[(String, Option<u32>)], at: i64) -> Result<()>;
}

/// What Discogs said of a record or a link.
pub trait UserDataDiscogs {
    /// Discogs' genres and styles found for albums, by album (those found none left out).
    fn discogs_genres(&self) -> Result<std::collections::HashMap<String, Vec<String>>>;

    /// What Discogs answered for these albums (genres and styles, or none), as one write.
    fn set_discogs_genres(&self, tx: &UserdataTx, found: &[(String, Vec<String>)], at: i64) -> Result<()>;

    /// What Discogs said of a subject (`app::discogs_facts`), and when; none where it was never asked.
    fn discogs_facts(&self, subject: &str) -> Result<Option<(i64, Option<String>)>>;

    /// What Discogs said of every subject of one kind (`prefix`: "album:"), where it said something (0.11, quick crates:
    /// the albums' labels for the crates).
    fn discogs_facts_of(&self, prefix: &str) -> Result<Vec<(String, String)>>;

    /// How many albums Discogs said something of, cheaply: one more may bring the crates a label. Not when: a round
    /// asks old albums again all along, which changes nothing, and reading every file for that is what the stamp is for.
    fn discogs_albums_stamp(&self) -> Result<i64>;

    fn set_discogs_facts(&self, tx: &UserdataTx, subject: &str, facts: Option<&str>, at: i64) -> Result<()>;

    /// Discogs' genres and styles of a linked release or master (none found: empty).
    fn set_discogs_link_genres(&self, tx: &UserdataTx, link: &str, genres: &[String], at: i64) -> Result<()>;

    /// Every linked release's or master's genres and styles.
    fn discogs_link_genres(&self) -> Result<HashMap<String, Vec<String>>>;

    /// The links asked about since `since`.
    fn discogs_links_asked(&self, since: i64) -> Result<HashSet<String>>;
}

/// A record held against its release: matched, complete.
pub trait UserDataReleaseMatches {
    /// The albums a renumber look matched to a release (0.9.6).
    fn renumber_matched(&self) -> Result<std::collections::HashSet<String>>;

    /// An album a renumber look matched to a release.
    fn set_renumber_matched(&self, tx: &UserdataTx, album: &str, at: i64) -> Result<()>;

    /// These albums' matches as kept: when each was looked for, and what was found (JSON; none: nothing).
    fn album_matches(&self, albums: &[String]) -> Result<std::collections::HashMap<String, (i64, Option<String>)>>;

    fn set_album_match(&self, tx: &UserdataTx, album: &str, found: Option<&str>, at: i64) -> Result<()>;

    /// When each album was last held against its releases (`app::incomplete`).
    fn album_complete_at(&self) -> Result<std::collections::HashMap<String, i64>>;

    /// The albums found missing tracks: (album, what it misses as JSON).
    fn albums_incomplete(&self) -> Result<Vec<(String, String)>>;

    fn set_album_complete(&self, tx: &UserdataTx, album: &str, found: Option<&str>, discs: Option<u32>, at: i64) -> Result<()>;

    /// When each album was last held against its releases by this rule (`COMPLETE_RULE`); one looked at by an older
    /// rule is left out, so it is looked at again first.
    fn album_complete_now(&self) -> Result<std::collections::HashMap<String, i64>>;
}

/// Releases as MusicBrainz gave them.
pub trait UserDataMusicBrainz {
    /// A release group's cover as last looked for (`Some(None)`: neither has one), and when.
    fn rg_cover(&self, rg: &str) -> Result<Option<(i64, Option<String>)>>;

    fn set_rg_cover(&self, tx: &UserdataTx, rg: &str, url: Option<&str>, at: i64) -> Result<()>;

    /// The releases not to ask about again: those found and asked since `found_since`, those not found and asked since
    /// `none_since`.
    fn mb_releases_asked(&self, found_since: i64, none_since: i64) -> Result<HashSet<String>>;

    /// When MusicBrainz was last asked for a release's facts (epoch s), and whether it had them; none where never (SCENARIOS-RN2
    /// RN2.2: an event reads what is due of its subject, by the works pass's own store).
    fn mb_release_asked(&self, release: &str) -> Result<Option<(i64, bool)>>;

    /// What MusicBrainz answered for a release (`facts`: JSON; none: no such release), with its works (id, title,
    /// composers as JSON, and the work each is a part of: a parent no longer named is forgotten), as one write.
    fn set_mb_release(&self, tx: &UserdataTx, release: &str, facts: Option<&str>, works: &[works::ReadWork], at: i64) -> Result<()>;

    /// The releases MusicBrainz knew that were kept before their works' parents were read (0.12): asked again first.
    fn mb_releases_without_parents(&self) -> Result<HashSet<String>>;

    /// The releases kept before their credits were read (OQ-CRED-2 (a): 0.17's, which kept only the performing roles): asked again
    /// first, at the works pass's pace.
    fn mb_releases_without_credits(&self) -> Result<HashSet<String>>;

    /// Whether a release's facts are due again whatever their time (SCENARIOS-RN2 RN2.2, RN2.3; asked for one release): kept before
    /// their works' parents or their credits (`mb_releases_without_parents`, `mb_releases_without_credits` hold it).
    fn mb_release_again(&self, release: &str) -> Result<bool>;

    /// Every release MusicBrainz knew, with what was read of it (JSON).
    fn mb_releases(&self) -> Result<HashMap<String, String>>;

    /// What was read of one release MusicBrainz knew (JSON); none where it wasn't read, or MusicBrainz didn't know it.
    fn mb_release(&self, release: &str) -> Result<Option<String>>;
}

/// Works and composers.
pub trait UserDataWorks {
    /// Every work's parent as read (0.12), by the work's MusicBrainz id.
    fn mb_work_parents(&self) -> Result<HashMap<String, works::KeptParent>>;

    /// Every work read, by its MusicBrainz id.
    fn mb_works(&self) -> Result<HashMap<String, works::KeptWork>>;

    /// Every composer key given out: key → (name, the key it is now).
    fn composer_keys(&self) -> Result<HashMap<String, (String, Option<String>)>>;

    /// Keys given out now (key, name), kept from their first time; and names now found to be another key (key, the key
    /// it is): once, never moved again.
    fn note_composer_keys(&self, tx: &UserdataTx, seen: &[(String, String)], aliases: &[(String, String)], at: i64) -> Result<()>;

    /// The tracks a work names (decision 0110), song → the work's title: what the library's read model shows.
    fn work_titles(&self) -> Result<HashMap<String, String>>;

    /// The work titles as the work-titles job worked them out (song → its work and that work's title), in one write that changes
    /// only the rows that differ: how many it wrote or forgot.
    fn set_work_titles(&self, tx: &UserdataTx, rows: &BTreeMap<String, (String, String)>) -> Result<usize>;

    /// What the passes found, cheaply (`app::classical`: read again when it moves): how many of each and when last.
    fn works_stamp(&self) -> Result<i64>;
}

/// Performance names and the persons they are.
pub trait UserDataPersons {
    /// Performance names and the persons they are, as found (alias, person, the person's name): from either side, the
    /// alias's asking left as it was.
    fn add_persons(&self, tx: &UserdataTx, found: &[(String, String, String)]) -> Result<()>;

    /// An artist asked about: their Discogs artist where MusicBrainz links one.
    fn set_artist_asked(&self, tx: &UserdataTx, artist: &str, discogs: Option<u64>, at: i64) -> Result<()>;

    /// The artists asked about since `since`.
    fn artists_asked(&self, since: i64) -> Result<HashSet<String>>;

    /// Every performance name with the person they are: alias → (person, the person's name).
    fn persons(&self) -> Result<HashMap<String, (String, String)>>;

    /// Every artist's Discogs artist, by MusicBrainz's link.
    fn artist_discogs(&self) -> Result<HashMap<String, u64>>;

    /// A Discogs artist's real name and aliases, as asked.
    fn set_discogs_names(&self, tx: &UserdataTx, discogs: u64, realname: Option<&str>, aliases: &[String], at: i64) -> Result<()>;

    /// Every Discogs artist's names: their real name (where Discogs gives one) and aliases.
    fn discogs_names(&self) -> Result<HashMap<u64, Vec<String>>>;

    /// The Discogs artists asked about since `since`.
    fn discogs_names_asked(&self, since: i64) -> Result<HashSet<u64>>;
}

impl UserDataOverrides for UserData {
    fn overrides(&self) -> Result<HashMap<String, overrides::Overrides>> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT album, field, value FROM record_overrides")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
        let mut out: HashMap<String, overrides::Overrides> = HashMap::new();
        for row in rows {
            let (album, field, value) = row?;
            if let Ok(v) = serde_json::from_str(&value) {
                out.entry(album).or_default().read(&field, v);
            }
        }
        Ok(out)
    }

    fn overrides_of(&self, album: &str) -> Result<overrides::Overrides> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT field, value FROM record_overrides WHERE album = ?1")?;
        let rows = st.query_map([album], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = overrides::Overrides::default();
        for row in rows {
            let (field, value) = row?;
            if let Ok(v) = serde_json::from_str(&value) {
                out.read(&field, v);
            }
        }
        Ok(out)
    }

    fn set_overrides(&self, tx: &UserdataTx, albums: &[String], facts: &[(String, Option<Value>)], at: i64) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        {
            let mut set = tx.prepare_cached("INSERT OR REPLACE INTO record_overrides (album, field, value, at) VALUES (?1, ?2, ?3, ?4)")?;
            let mut reset = tx.prepare_cached("DELETE FROM record_overrides WHERE album = ?1 AND field = ?2")?;
            for album in albums {
                for (field, value) in facts {
                    match value {
                        Some(v) => set.execute(params![album, field, v.to_string(), at])?,
                        None => reset.execute(params![album, field])?,
                    };
                }
            }
        }
        Ok(())
    }

    fn overrides_stamp(&self, field: Option<&str>) -> Result<i64> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let (n, sum): (i64, i64) = self.reader()?.query_row(
            "SELECT count(*), coalesce(sum(at + length(value) * 1000003 + unicode(value) * 7919), 0) FROM record_overrides
             WHERE ?1 IS NULL OR field = ?1",
            [field],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(n.wrapping_mul(1_000_003).wrapping_add(sum))
    }

    fn set_classical_mark(&self, tx: &UserdataTx, album: &str, mark: Option<cratarr_domain::record::ClassicalMark>, at: i64) -> Result<()> {
        let value = mark.map(|m| serde_json::Value::from(m == cratarr_domain::record::ClassicalMark::Classical));
        self.set_overrides(tx, &[album.to_string()], &[("classical".into(), value)], at)
    }

    fn classical_mark(&self, album: &str) -> Result<Option<cratarr_domain::record::ClassicalMark>> {
        Ok(self.overrides_of(album)?.classical.map(works::mark_of))
    }

    fn marks_stamp(&self) -> Result<i64> {
        self.overrides_stamp(Some("classical"))
    }
}

impl UserDataReleaseTypes for UserData {
    fn release_types(&self) -> Result<std::collections::HashMap<String, (Option<String>, Vec<String>)>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT key, primary_type, secondary FROM release_types WHERE primary_type IS NOT NULL OR secondary <> ''")?;
        let rows = st.query_map([], |r| {
            let secondary: String = r.get(2)?;
            Ok((r.get::<_, String>(0)?, (r.get::<_, Option<String>>(1)?, secondary.split('\u{1f}').filter(|s| !s.is_empty()).map(str::to_string).collect())))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn release_types_asked(&self, prefix: &str, since: i64) -> Result<std::collections::HashSet<String>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare(
            "SELECT key FROM release_types WHERE substr(key, 1, length(?1)) = ?1 AND (primary_type IS NOT NULL OR at >= ?2)
             AND NOT (rule < ?3 AND substr(key, 1, 3) = 'mb:') AND NOT (rule < 1 AND substr(key, 1, 3) = 'dc:')",
        )?;
        let rows = st.query_map(params![prefix, since, RELEASE_TYPES_RULE], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|k| k.ok().map(|k| k[prefix.len()..].to_string())).collect())
    }

    fn release_type_asked(&self, key: &str) -> Result<Option<(i64, bool)>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(
            "SELECT at, primary_type IS NOT NULL FROM release_types WHERE key = ?1
             AND NOT (rule < ?2 AND substr(key, 1, 3) = 'mb:') AND NOT (rule < 1 AND substr(key, 1, 3) = 'dc:')",
        )?;
        Ok(st.query_map(params![key, RELEASE_TYPES_RULE], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, bool>(1)?)))?.next().transpose()?)
    }

    fn original_year_asked(&self, release: &str) -> Result<Option<(i64, bool)>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT at, year IS NOT NULL FROM original_years WHERE release = ?1")?;
        Ok(st.query_map([release], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, bool>(1)?)))?.next().transpose()?)
    }

    fn set_release_types(&self, tx: &UserdataTx, found: &[(String, Option<String>, Vec<String>)], at: i64) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        {
            let mut st = tx.prepare("INSERT OR REPLACE INTO release_types (key, primary_type, secondary, at, rule) VALUES (?1, ?2, ?3, ?4, ?5)")?;
            for (key, primary, secondary) in found {
                st.execute(params![key, primary, secondary.join("\u{1f}"), at, RELEASE_TYPES_RULE])?;
            }
        }
        Ok(())
    }

    fn original_years(&self) -> Result<std::collections::HashMap<String, u32>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT release, year FROM original_years WHERE year IS NOT NULL")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?.clamp(0, i64::from(u32::MAX)) as u32)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn original_years_asked(&self, since: i64) -> Result<std::collections::HashSet<String>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT release FROM original_years WHERE year IS NOT NULL OR at >= ?1")?;
        let rows = st.query_map([since], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn set_original_years(&self, tx: &UserdataTx, found: &[(String, Option<u32>)], at: i64) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        {
            let mut st = tx.prepare("INSERT OR REPLACE INTO original_years (release, year, at) VALUES (?1, ?2, ?3)")?;
            for (release, year) in found {
                st.execute(params![release, year, at])?;
            }
        }
        Ok(())
    }
}

impl UserDataDiscogs for UserData {
    fn discogs_genres(&self) -> Result<std::collections::HashMap<String, Vec<String>>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT album, genres FROM discogs_genres WHERE genres <> ''")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?.split('\u{1f}').map(str::to_string).collect())))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn set_discogs_genres(&self, tx: &UserdataTx, found: &[(String, Vec<String>)], at: i64) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        {
            let mut st = tx.prepare("INSERT OR REPLACE INTO discogs_genres (album, genres, at) VALUES (?1, ?2, ?3)")?;
            for (album, genres) in found {
                st.execute(params![album, genres.join("\u{1f}"), at])?;
            }
        }
        Ok(())
    }

    fn discogs_facts(&self, subject: &str) -> Result<Option<(i64, Option<String>)>> {
        // SE2: the records' Discogs facts and references here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        use rusqlite::OptionalExtension;
        Ok(self.reader()?.query_row("SELECT at, facts FROM discogs_facts WHERE subject = ?1", [subject], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }

    fn discogs_facts_of(&self, prefix: &str) -> Result<Vec<(String, String)>> {
        // SE2: the records' Discogs facts and references here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT subject, facts FROM discogs_facts WHERE substr(subject, 1, ?2) = ?1 AND facts IS NOT NULL")?;
        let rows = st.query_map(params![prefix, prefix.chars().count() as i64], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn discogs_albums_stamp(&self) -> Result<i64> {
        // SE2: the records' Discogs facts and references here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        Ok(self.reader()?.query_row("SELECT count(*) FROM discogs_facts WHERE subject >= 'album:' AND subject < 'album;' AND facts IS NOT NULL", [], |r| r.get(0))?)
    }

    fn set_discogs_facts(&self, tx: &UserdataTx, subject: &str, facts: Option<&str>, at: i64) -> Result<()> {
        // SE2: the records' Discogs facts and references here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute("INSERT OR REPLACE INTO discogs_facts (subject, at, facts) VALUES (?1, ?2, ?3)", params![subject, at, facts])?;
        Ok(())
    }

    fn set_discogs_link_genres(&self, tx: &UserdataTx, link: &str, genres: &[String], at: i64) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute("INSERT OR REPLACE INTO discogs_link_genres (link, genres, at) VALUES (?1, ?2, ?3)", params![link, genres.join("\u{1f}"), at])?;
        Ok(())
    }

    fn discogs_link_genres(&self) -> Result<HashMap<String, Vec<String>>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT link, genres FROM discogs_link_genres")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, cratarr_index::serve::index_rows::words(&r.get::<_, String>(1)?))))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn discogs_links_asked(&self, since: i64) -> Result<HashSet<String>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT link FROM discogs_link_genres WHERE at >= ?1")?;
        let rows = st.query_map([since], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

impl UserDataReleaseMatches for UserData {
    fn renumber_matched(&self) -> Result<std::collections::HashSet<String>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT album FROM renumber_matched")?;
        let rows = st.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn set_renumber_matched(&self, tx: &UserdataTx, album: &str, at: i64) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute("INSERT OR REPLACE INTO renumber_matched (album, at) VALUES (?1, ?2)", params![album, at])?;
        Ok(())
    }

    fn album_matches(&self, albums: &[String]) -> Result<std::collections::HashMap<String, (i64, Option<String>)>> {
        // SE2: the records' MusicBrainz matches here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT at, found FROM album_matches WHERE album = ?1")?;
        let mut out = std::collections::HashMap::new();
        for a in albums {
            if let Some(row) = st.query_map([a], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?)))?.next() {
                out.insert(a.clone(), row?);
            }
        }
        Ok(out)
    }

    fn set_album_match(&self, tx: &UserdataTx, album: &str, found: Option<&str>, at: i64) -> Result<()> {
        // SE2: the records' MusicBrainz matches here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute("INSERT OR REPLACE INTO album_matches (album, at, found) VALUES (?1, ?2, ?3)", params![album, at, found])?;
        Ok(())
    }

    fn album_complete_at(&self) -> Result<std::collections::HashMap<String, i64>> {
        // SE2: the incoming's album_complete read here, made as the incoming.
        let _incoming = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Incoming>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT album, at FROM album_complete")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn albums_incomplete(&self) -> Result<Vec<(String, String)>> {
        // SE2: the incoming's album_complete read here, made as the incoming.
        let _incoming = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Incoming>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT album, found FROM album_complete WHERE found IS NOT NULL")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn set_album_complete(&self, tx: &UserdataTx, album: &str, found: Option<&str>, discs: Option<u32>, at: i64) -> Result<()> {
        // SE2: the incoming's album_complete written here, made as the incoming.
        let _incoming = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Incoming>();
        tx.execute(
            "INSERT OR REPLACE INTO album_complete (album, at, found, discs, rule) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![album, at, found, discs, COMPLETE_RULE],
        )?;
        Ok(())
    }

    fn album_complete_now(&self) -> Result<std::collections::HashMap<String, i64>> {
        // SE2: the incoming's album_complete read here, made as the incoming.
        let _incoming = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Incoming>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT album, at FROM album_complete WHERE rule >= ?1")?;
        let rows = st.query_map([COMPLETE_RULE], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

impl UserDataMusicBrainz for UserData {
    fn rg_cover(&self, rg: &str) -> Result<Option<(i64, Option<String>)>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        Ok(self.reader()?.query_row("SELECT at, url FROM rg_covers WHERE rg = ?1", [rg], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }

    fn set_rg_cover(&self, tx: &UserdataTx, rg: &str, url: Option<&str>, at: i64) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute("INSERT OR REPLACE INTO rg_covers (rg, url, at) VALUES (?1, ?2, ?3)", params![rg, url, at])?;
        Ok(())
    }

    fn mb_releases_asked(&self, found_since: i64, none_since: i64) -> Result<HashSet<String>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT release FROM mb_releases WHERE at >= CASE WHEN found <> 0 THEN ?1 ELSE ?2 END")?;
        let rows = st.query_map(params![found_since, none_since], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn mb_release_asked(&self, release: &str) -> Result<Option<(i64, bool)>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT at, found <> 0 FROM mb_releases WHERE release = ?1")?;
        Ok(st.query_map([release], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, bool>(1)?)))?.next().transpose()?)
    }

    fn set_mb_release(&self, tx: &UserdataTx, release: &str, facts: Option<&str>, works: &[works::ReadWork], at: i64) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute(
            "INSERT OR REPLACE INTO mb_releases (release, found, facts, at) VALUES (?1, ?2, ?3, ?4)",
            params![release, facts.is_some(), facts.unwrap_or("{}"), at],
        )?;
        {
            let mut st = tx.prepare_cached("INSERT OR REPLACE INTO mb_works (work, title, composers, at) VALUES (?1, ?2, ?3, ?4)")?;
            let mut parent = tx.prepare_cached("INSERT OR REPLACE INTO mb_work_parents (work, parent, title, number, at) VALUES (?1, ?2, ?3, ?4, ?5)")?;
            let mut orphan = tx.prepare_cached("DELETE FROM mb_work_parents WHERE work = ?1")?;
            for (work, title, composers, of) in works {
                st.execute(params![work, title, composers, at])?;
                match of {
                    Some((p, p_title, number)) => parent.execute(params![work, p, p_title, number, at])?,
                    None => orphan.execute([work])?,
                };
            }
        }
        Ok(())
    }

    fn mb_releases_without_parents(&self) -> Result<HashSet<String>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT release FROM mb_releases WHERE found <> 0 AND coalesce(json_extract(facts, '$.with_parents'), 0) = 0")?;
        let rows = st.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn mb_releases_without_credits(&self) -> Result<HashSet<String>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT release FROM mb_releases WHERE found <> 0 AND coalesce(json_extract(facts, '$.with_credits'), 0) = 0")?;
        let rows = st.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn mb_release_again(&self, release: &str) -> Result<bool> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM mb_releases WHERE release = ?1 AND found <> 0
             AND (coalesce(json_extract(facts, '$.with_parents'), 0) = 0 OR coalesce(json_extract(facts, '$.with_credits'), 0) = 0))",
        )?;
        Ok(st.query_row([release], |r| r.get(0))?)
    }

    fn mb_releases(&self) -> Result<HashMap<String, String>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT release, facts FROM mb_releases WHERE found <> 0")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn mb_release(&self, release: &str) -> Result<Option<String>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT facts FROM mb_releases WHERE release = ?1 AND found <> 0")?;
        Ok(st.query_map([release], |r| r.get::<_, String>(0))?.next().transpose()?)
    }
}

impl UserDataWorks for UserData {
    fn mb_work_parents(&self) -> Result<HashMap<String, works::KeptParent>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT work, parent, title, number FROM mb_work_parents")?;
        let rows = st.query_map([], |r| {
            let number: Option<i64> = r.get(3)?;
            Ok((r.get::<_, String>(0)?, (r.get::<_, String>(1)?, r.get::<_, String>(2)?, number.and_then(|n| u32::try_from(n).ok()))))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn mb_works(&self) -> Result<HashMap<String, works::KeptWork>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT work, title, composers FROM mb_works")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, String>(1)?, r.get::<_, String>(2)?))))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn composer_keys(&self) -> Result<HashMap<String, (String, Option<String>)>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT key, name, alias_of FROM composer_keys")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?))))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn note_composer_keys(&self, tx: &UserdataTx, seen: &[(String, String)], aliases: &[(String, String)], at: i64) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        {
            let mut add = tx.prepare_cached("INSERT OR IGNORE INTO composer_keys (key, name, at) VALUES (?1, ?2, ?3)")?;
            for (key, name) in seen {
                add.execute(params![key, name, at])?;
            }
            let mut alias = tx.prepare_cached("UPDATE composer_keys SET alias_of = ?2 WHERE key = ?1 AND alias_of IS NULL AND key <> ?2")?;
            for (key, to) in aliases {
                alias.execute(params![key, to])?;
            }
        }
        Ok(())
    }

    fn work_titles(&self) -> Result<HashMap<String, String>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT song, title FROM work_titles")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn set_work_titles(&self, tx: &UserdataTx, rows: &BTreeMap<String, (String, String)>) -> Result<usize> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        // Through the store's one writer (SE1 by type), as every write here: `db()` is the tests' alone, so a release build has none.
        let kept: HashMap<String, (String, String)> = {
            let mut st = tx.prepare("SELECT song, work, title FROM work_titles")?;
            let kept = st.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?.collect::<rusqlite::Result<_>>()?;
            kept
        };
        let mut n = 0;
        let mut put = tx.prepare_cached("INSERT OR REPLACE INTO work_titles (song, work, title) VALUES (?1, ?2, ?3)")?;
        let mut gone = tx.prepare_cached("DELETE FROM work_titles WHERE song = ?1")?;
        for (song, (work, title)) in rows {
            if !kept.get(song).is_some_and(|k| k.0 == *work && k.1 == *title) {
                put.execute(params![song, work, title])?;
                n += 1;
            }
        }
        for song in kept.keys().filter(|s| !rows.contains_key(*s)) {
            gone.execute([song])?;
            n += 1;
        }
        Ok(n)
    }

    fn works_stamp(&self) -> Result<i64> {
        let db = self.reader()?;
        let mut stamp: i64 = 0;
        for table in ["mb_releases", "mb_works", "mb_work_parents", "artist_person", "discogs_names", "discogs_link_genres"] {
            let (n, at): (i64, i64) = db.query_row(&format!("SELECT count(*), coalesce(sum(at), 0) FROM {table}"), [], |r| Ok((r.get(0)?, r.get(1)?)))?;
            stamp = stamp.wrapping_mul(31).wrapping_add(n).wrapping_mul(31).wrapping_add(at);
        }
        Ok(stamp)
    }
}

impl UserDataPersons for UserData {
    fn add_persons(&self, tx: &UserdataTx, found: &[(String, String, String)]) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        {
            let mut st = tx.prepare_cached(
                "INSERT INTO artist_person (artist, person, name, at) VALUES (?1, ?2, ?3, 0)
                     ON CONFLICT (artist) DO UPDATE SET person = excluded.person, name = excluded.name",
            )?;
            for (alias, person, name) in found.iter().filter(|(a, p, _)| a != p) {
                st.execute(params![alias, person, name])?;
            }
        }
        Ok(())
    }

    fn set_artist_asked(&self, tx: &UserdataTx, artist: &str, discogs: Option<u64>, at: i64) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute(
            "INSERT INTO artist_person (artist, discogs, at) VALUES (?1, ?2, ?3)
             ON CONFLICT (artist) DO UPDATE SET discogs = excluded.discogs, at = excluded.at",
            params![artist, discogs.map(|d| d as i64), at],
        )?;
        Ok(())
    }

    fn artists_asked(&self, since: i64) -> Result<HashSet<String>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT artist FROM artist_person WHERE at > 0 AND at >= ?1")?;
        let rows = st.query_map([since], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn persons(&self) -> Result<HashMap<String, (String, String)>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT artist, person, coalesce(name, '') FROM artist_person WHERE person IS NOT NULL AND person <> artist")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, String>(1)?, r.get::<_, String>(2)?))))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn artist_discogs(&self) -> Result<HashMap<String, u64>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT artist, discogs FROM artist_person WHERE discogs IS NOT NULL")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?.max(0) as u64)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn set_discogs_names(&self, tx: &UserdataTx, discogs: u64, realname: Option<&str>, aliases: &[String], at: i64) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute(
            "INSERT OR REPLACE INTO discogs_names (discogs, realname, aliases, at) VALUES (?1, ?2, ?3, ?4)",
            params![discogs as i64, realname, aliases.join("\u{1f}"), at],
        )?;
        Ok(())
    }

    fn discogs_names(&self) -> Result<HashMap<u64, Vec<String>>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT discogs, realname, aliases FROM discogs_names")?;
        let rows = st.query_map([], |r| {
            let (id, real, aliases): (i64, Option<String>, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
            let names = real.into_iter().chain(aliases.split('\u{1f}').map(str::to_string)).filter(|n| !n.trim().is_empty()).collect();
            Ok((id.max(0) as u64, names))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn discogs_names_asked(&self, since: i64) -> Result<HashSet<u64>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT discogs FROM discogs_names WHERE at >= ?1")?;
        let rows = st.query_map([since], |r| Ok(r.get::<_, i64>(0)?.max(0) as u64))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
mod tests;
