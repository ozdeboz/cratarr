//! Health's fixes (0.9.7, the owner: every metadata problem gets a proposed fix with its source; core facts are written
//! into the files after an administrator approves, never before): what a finding's album would get, from where, and
//! how sure that is. Applied one at a time or every certain one at once: written into the tracks' tags (the audio
//! untouched, through `retag::rewrite`'s checked copy), the values before kept for Undo, the album read again at once.
//!
//! - **Year**: MusicBrainz's first release date of the album's release (the original years kept, `originals`).
//! - **Genre**: the album's strongest genre among the library's words (`app::words`); certain where two sources say it.
//! - **Album artist, MusicBrainz ids**: from a match with MusicBrainz's releases (`app::matching`), certain where every
//!   track is within 2 s and has its title.

use cratarr_discography::discography_catalogue::CatalogueReferences;
use cratarr_discography::serve::served_library::ServedLibrary;
use cratarr_domain::ids::FolderKey;
use std::path::PathBuf;

use anyhow::Result;

use cratarr_base::{app::fixes_base::Choice, app::fixes_base::Fix};
pub(crate) use cratarr_base::app::fixes_base::values;
use cratarr_discography::discography_data::UserDataReleaseTypes;
use cratarr_catalogue::catalogue_folder_rules::CatalogueFolderRules;
use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueTags};

/// The files a fix of an album writes: every copy's, or the copy `at` alone.
fn track_paths(library: &std::sync::Arc<cratarr_index::serve::library::Library>, catalogue: &std::sync::Arc<cratarr_store::catalogue::Catalogue>, album: &str, at: Option<&(i64, String)>) -> Result<Vec<PathBuf>> {
    Ok(cratarr_base::app::renumber_base::files_in(library, catalogue, album, at)?.into_iter().map(|t| t.path).collect())
}

/// Whether a finding's fixes come of a match with MusicBrainz's releases (`records::matching`, which asks): the top asks it for the
/// albums [`to_match`] names. Every other finding's come of what Cratarr keeps ([`of_finding`]).
pub fn by_match(finding: &str) -> bool {
    matches!(finding, "library:album-artist" | "library:musicbrainz")
}

/// The albums a finding [`by_match`] names: every library in use's, as Health finds them (the owner, 2026-11-02). Blocking.
pub fn to_match(library: &cratarr_index::serve::library::Library, catalogue: &cratarr_store::catalogue::Catalogue, finding: &str) -> Result<Vec<String>> {
    let lacking = library.lacking(&catalogue.sourced_records(None)?)?;
    let ids = |pick: fn(&cratarr_index::serve::library::Lacks) -> bool| lacking.iter().filter(|r| pick(r)).map(|r| r.id.clone()).collect();
    Ok(match finding {
        "library:album-artist" => ids(|r| r.album_artist),
        "library:musicbrainz" => ids(|r| r.musicbrainz),
        _ => Vec::new(),
    })
}

/// The fixes of a finding from what Cratarr keeps (`library:year`, `library:genre`, `library:rules`, a file's `files:…`), for each of
/// its albums that has one, the certain first: every library in use's albums, as Health finds them (the owner, 2026-11-02).
/// Missing genres and years take Discogs' facts as kept (SCENARIOS-CRED CRED.21; the owner's 04:43 rule: a GET asks no source); the
/// one scheduled Discogs job reads the records that show none (CRED.11 (g), T-CRED-28), and what it keeps shows here. Blocking.
pub fn of_finding(library: &std::sync::Arc<cratarr_index::serve::library::Library>, catalogue: &std::sync::Arc<cratarr_store::catalogue::Catalogue>, userdata: &cratarr_store::userdata::UserData, finding: &str) -> Result<Vec<Fix>> {
    // Tracks shorter than their length (0.9.14): a fix a track.
    if finding.starts_with("files:") {
        return super::length_fixes::of_finding(library, catalogue, finding);
    }
    let lacking: Vec<cratarr_index::serve::library::Lacks> = library.lacking(&catalogue.sourced_records(None)?)?;
    let mut fixes = match finding {
        "library:year" => year_fixes(library, catalogue, userdata, lacking.iter().filter(|r| r.year).map(|r| r.id.as_str()), None)?,
        "library:genre" => genre_fixes(library, catalogue, lacking.iter().filter(|r| r.genre).map(|r| r.id.as_str()), None)?,
        "library:rules" => ruled_albums(library, catalogue)?.iter().filter_map(|a| rule_fix(library, catalogue, a, None).transpose()).collect::<Result<Vec<_>>>()?,
        _ => Vec::new(),
    };
    certain_first(&mut fixes);
    Ok(fixes)
}

/// A finding's fixes in their order: the certain first, then by their id.
pub fn certain_first(fixes: &mut [Fix]) {
    fixes.sort_by(|a, b| (a.certainty != cratarr_domain::release_match::Certainty::Certain).cmp(&(b.certainty != cratarr_domain::release_match::Certainty::Certain)).then_with(|| a.id.cmp(&b.id)));
}

/// The fix of each album without a year whose release MusicBrainz dated: its first release's year, as `date`.
fn year_fixes<'a>(library: &std::sync::Arc<cratarr_index::serve::library::Library>, catalogue: &std::sync::Arc<cratarr_store::catalogue::Catalogue>, userdata: &cratarr_store::userdata::UserData, albums: impl Iterator<Item = &'a str>, at: Option<&(i64, String)>) -> Result<Vec<Fix>> {
    let years = userdata.original_years()?;
    let mut out = Vec::new();
    for album in albums {
        let Some((release, _, _)) = library.album_names(album)? else { continue };
        // MusicBrainz's first release date, else Discogs' master's year (0.9.8).
        let (year, source, certainty, why) = match release.as_ref().and_then(|r| years.get(r)) {
            Some(y) => (*y, "MusicBrainz", cratarr_domain::release_match::Certainty::Certain, "Its release's first release date on MusicBrainz"),
            None => match cratarr_records::app::discogs_facts::album_kept(userdata, album)?.and_then(|f| f.year) {
                Some(y) => (y, "Discogs", cratarr_domain::release_match::Certainty::Likely, "Its master's year on Discogs"),
                None => continue,
            },
        };
        let paths = track_paths(library, catalogue, album, at)?;
        out.push(Fix {
            id: format!("year:{album}"),
            album: album.to_string(),
            field: "year",
            from: None,
            to: year.to_string(),
            source: source.into(),
            certainty,
            why: why.into(),
            writes: paths.into_iter().map(|p| (p, vec![("date", Some(year.to_string()))])).collect(),
            candidates: Vec::new(),
        });
    }
    Ok(out)
}

/// The fix of each album without a genre that the library's words give one: its strongest genre, certain where two
/// sources or more say it.
fn genre_fixes<'a>(library: &std::sync::Arc<cratarr_index::serve::library::Library>, catalogue: &std::sync::Arc<cratarr_store::catalogue::Catalogue>, albums: impl Iterator<Item = &'a str>, at: Option<&(i64, String)>) -> Result<Vec<Fix>> {
    use cratarr_base::app::words::store::Kind;
    let stored = cratarr_records::app::words::stored(catalogue)?;
    let mut out = Vec::new();
    for album in albums {
        let Some(found) = stored.records.get(album) else { continue };
        let of = move |kind: Kind| found.kinds.iter().filter(move |k| k.kind == kind).flat_map(move |k| k.words.iter().map(move |w| (kind, w)));
        let Some((_, best)) = of(Kind::Genre).next() else { continue };
        let paths = track_paths(library, catalogue, album, at)?;
        let said = |w: &cratarr_records::app::words::store::Word| names(&w.sources.iter().map(|s| s.name().to_string()).collect::<Vec<_>>());
        let sources = said(best);
        let candidates: Vec<Choice> = of(Kind::Genre)
            .chain(of(Kind::Style))
            .map(|(kind, w)| Choice { word: w.word.clone(), kind, source: said(w), certainty: if w.sources.len() >= 2 { cratarr_domain::release_match::Certainty::Certain } else { cratarr_domain::release_match::Certainty::Likely } })
            .collect();
        out.push(Fix {
            id: format!("genre:{album}"),
            album: album.to_string(),
            field: "genre",
            from: None,
            to: best.word.clone(),
            source: sources.clone(),
            certainty: if best.sources.len() >= 2 { cratarr_domain::release_match::Certainty::Certain } else { cratarr_domain::release_match::Certainty::Likely },
            why: format!("The genre {sources} give it most"),
            writes: paths.into_iter().map(|p| (p, vec![("genre", Some(best.word.clone()))])).collect(),
            candidates,
        });
    }
    Ok(out)
}

/// The albums whose files' genres or artists a rule names otherwise (0.9.7): the files' tags as the catalogue read
/// them, each split by its library's encoding (OQ-GEN-22), held against the install's aliases. None without aliases.
pub fn ruled_albums(library: &cratarr_index::serve::library::Library, catalogue: &std::sync::Arc<cratarr_store::catalogue::Catalogue>) -> Result<Vec<String>> {
    let rules = catalogue.folder_rules();
    if rules.install().genre_aliases.is_empty() && rules.install().artist_aliases.is_empty() {
        return Ok(Vec::new());
    }
    let cat = catalogue;
    let mut places = Vec::new();
    for (folder, rel, name, value) in cat.tag_values(&["genre", "artist", "albumartist"])? {
        let (parts, aliases) = parts_of(rules.encoding(FolderKey::of_row(folder)), rules.install(), &name, &value);
        if parts.iter().any(|v| cratarr_domain::list_values::aliased(v, aliases) != v.trim()) {
            places.push((folder, rel));
        }
    }
    library.albums_of_files(&places)
}

/// A value of `field` in its parts as its library writes them (the core's one rule, `list_values::parts`: a genre by the one
/// split, artists by the library's artist separators), with the aliases that name them.
fn parts_of<'r>(encoding: &cratarr_domain::list_values::Encoding, rules: &'r cratarr_domain::list_values::Rules, field: &str, value: &str) -> (Vec<String>, &'r [cratarr_domain::list_values::Alias]) {
    let aliases = if field == "genre" { &rules.genre_aliases } else { &rules.artist_aliases };
    (cratarr_domain::list_values::parts(encoding, field, value), aliases)
}

/// An album's rule fix: its tracks' genres and artists as the rules name them, where any differs (each value split as
/// its library splits it, aliased, written joined by "; "); certain, the rules being the administrator's own.
pub fn rule_fix(library: &std::sync::Arc<cratarr_index::serve::library::Library>, catalogue: &std::sync::Arc<cratarr_store::catalogue::Catalogue>, album: &str, at: Option<&(i64, String)>) -> Result<Option<Fix>> {
    let rules = catalogue.folder_rules();
    if rules.install().genre_aliases.is_empty() && rules.install().artist_aliases.is_empty() {
        return Ok(None);
    }
    let names = ["genre", "artist", "albumartist"];
    let (mut writes, mut said) = (Vec::new(), Vec::<String>::new());
    for track in cratarr_base::app::renumber_base::files_in(library, catalogue, album, at)? {
        let encoding = rules.encoding(FolderKey::of_row(track.place.0));
        let now = values(&track.path, &names)?;
        let mut set = Vec::new();
        for (name, value) in names.iter().zip(now) {
            let Some(value) = value else { continue };
            let (parts, aliases) = parts_of(encoding, rules.install(), name, &value);
            let named: Vec<String> = parts.iter().map(|p| cratarr_domain::list_values::aliased(p, aliases)).collect();
            if named.iter().zip(&parts).any(|(n, p)| n != p.trim()) {
                for (n, p) in named.iter().zip(&parts).filter(|(n, p)| *n != p.trim()) {
                    let line = format!("{} → {n}", p.trim());
                    if !said.contains(&line) {
                        said.push(line);
                    }
                }
                set.push((*name, Some(cratarr_domain::list_values::dedupe(named).join("; "))));
            }
        }
        if !set.is_empty() {
            writes.push((track.path, set));
        }
    }
    let Some((first, rest)) = said.split_first() else { return Ok(None) };
    let (from, to) = first.split_once(" → ").map(|(f, t)| (f.to_string(), t.to_string())).unwrap_or_default();
    Ok(Some(Fix {
        id: format!("rule:{album}"),
        album: album.to_string(),
        field: "rule",
        from: Some(from),
        to,
        source: "Rule".into(),
        certainty: cratarr_domain::release_match::Certainty::Certain,
        why: if rest.is_empty() { format!("Rule: {first}") } else { format!("Rules: {first}, {}", rest.join(", ")) },
        writes,
        candidates: Vec::new(),
    }))
}

/// Sources as said: "MusicBrainz", "MusicBrainz and Discogs", "MusicBrainz, Discogs and Last.fm".
fn names(sources: &[String]) -> String {
    let shown: Vec<&str> = sources
        .iter()
        .map(|s| match s.as_str() {
            "musicbrainz" => "MusicBrainz",
            "discogs" => "Discogs",
            "lastfm" => "Last.fm",
            "files" => "the files",
            "household" => "the shared tags",
            other => other,
        })
        .collect();
    match shown.split_last() {
        None => String::new(),
        Some((last, [])) => last.to_string(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// What a record's copy at (`folder`, `dir`) lacks: the row copy's are the library's, and another's only its own files can
/// say, as `albums` holds the row copy's facts. None where it lacks nothing, or is not there. Blocking.
fn lacks_at(library: &cratarr_index::serve::library::Library, catalogue: &cratarr_store::catalogue::Catalogue, album: &str, folder: FolderKey, dir: &str) -> Result<Option<cratarr_index::serve::library::Lacks>> {
    if library.row_copy(album)?.is_some_and(|c| c.folder == folder && c.dir == dir) {
        return library.lacks_of(album, &catalogue.sourced_records(Some(album))?);
    }
    let Some((_, artist, name)) = library.album_names(album)? else { return Ok(None) };
    let tags: Vec<cratarr_domain::naming::Tags> = catalogue.album_tags(folder, dir)?.into_iter().map(|(_, t)| cratarr_domain::naming::Tags(t)).collect();
    // A fact field's value through the one tag rule: a stamped ALBUMARTIST is one the files lack (WM.3).
    let has = |t: &cratarr_domain::naming::Tags, n: &str| t.first(n).and_then(|v| cratarr_catalogue::catalogue_ext::served::fact_value(n, v)).is_some();
    let on_all = |n: &str| tags.iter().all(|t| has(t, n));
    let on_any = |n: &str| tags.iter().any(|t| has(t, n));
    let first = library.first_file_of(album, folder, dir)?;
    let lacks = cratarr_index::serve::library::Lacks {
        id: album.to_string(),
        name,
        artist,
        cover: library.art_at(folder, dir, first)?.is_none(),
        year: !tags.iter().any(|t| t.release_year().is_some()),
        genre: !on_any("genre"),
        album_artist: !on_all("albumartist"),
        track_no: !on_all("tracknumber"),
        musicbrainz: !on_any("musicbrainz_albumid"),
        // The record's, whichever copy (issue #3).
        source: catalogue.sourced_records(Some(album))?.is_empty(),
    };
    Ok(lacks.any().then_some(lacks))
}

/// The fixes one album has from what Cratarr keeps (0.9.7, Incoming's intake: what an arrival would get before it is kept), wherever
/// it is: a rule's, a year, a genre; and what it lacks, by which the top asks a match (`records::matching`) and a cover
/// ([`cover_of`]); none lacking, none of either. `at`: the copy they are for, as (catalogue folder, folder in it): what it lacks and
/// its files alone, as the "Before adding" sheet says (Q20). Discogs' genres, styles and year as kept (CRED.21: no plan's read asks
/// Discogs; the one scheduled Discogs job and the record's open read it, as jobs). Blocking.
pub fn of_album(library: &std::sync::Arc<cratarr_index::serve::library::Library>, catalogue: &std::sync::Arc<cratarr_store::catalogue::Catalogue>, userdata: &cratarr_store::userdata::UserData, album: &str, at: Option<&(i64, String)>) -> Result<(Vec<Fix>, Option<cratarr_index::serve::library::Lacks>)> {
    let lacks = match at {
        Some((folder, dir)) => lacks_at(library, catalogue, album, FolderKey::of_row(*folder), dir),
        None => library.lacks_of(album, &catalogue.sourced_records(Some(album))?),
    }?;
    let Some(l) = lacks else { return Ok((Vec::new(), None)) };
    let mut out: Vec<Fix> = rule_fix(library, catalogue, album, at)?.into_iter().collect();
    if l.year {
        out.extend(year_fixes(library, catalogue, userdata, std::iter::once(album), at)?);
    }
    if l.genre {
        out.extend(genre_fixes(library, catalogue, std::iter::once(album), at)?);
    }
    Ok((out, Some(l)))
}

/// A cover for an album without one: the first the cover look finds, certain from the Cover Art Archive; none where it finds none, or
/// could not look.
pub async fn cover_of(library: &std::sync::Arc<cratarr_index::serve::library::Library>, userdata: &std::sync::Arc<cratarr_store::userdata::UserData>, album: &str, by: cratarr_outside::app::outside::By) -> Option<Fix> {
    let c = cratarr_records::app::covers::candidates(library, userdata, album, by).await.ok()?.candidates.into_iter().next()?;
    let size = c.width.zip(c.height).map(|(w, h)| format!(" · {w}×{h}")).unwrap_or_default();
    Some(Fix {
        id: format!("cover:{album}"),
        album: album.to_string(),
        field: "cover",
        from: None,
        to: c.url.clone(),
        source: if c.from == "discogs" { "Discogs" } else { "Cover Art Archive" }.into(),
        certainty: if c.from == "coverartarchive" { cratarr_domain::release_match::Certainty::Certain } else { cratarr_domain::release_match::Certainty::Likely },
        why: format!("{}{size}", c.what),
        writes: Vec::new(),
        candidates: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Shared", never "household" (the owner, 2026-12-06; 0.18.11): a file's words name the shared tags so.
    #[test]
    fn a_files_words_say_the_shared_tags() {
        assert_eq!(names(&["household".into()]), "the shared tags");
        assert_eq!(names(&["musicbrainz".into(), "household".into()]), "MusicBrainz and the shared tags");
    }

    #[test]
    fn sources_are_said_as_a_list() {
        assert_eq!(names(&["musicbrainz".into()]), "MusicBrainz");
        assert_eq!(names(&["musicbrainz".into(), "discogs".into(), "lastfm".into()]), "MusicBrainz, Discogs and Last.fm");
        assert_eq!(names(&[]), "");
        // The tags everyone here shares (the point release's wording in docs/plans.md).
        assert_eq!(names(&["household".into(), "musicbrainz".into()]), "the shared tags and MusicBrainz");
    }
}
