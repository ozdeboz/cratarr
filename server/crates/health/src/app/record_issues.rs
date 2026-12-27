//! A record's issues as Health and the record's own Health both read them (SCENARIOS-HS01 RI.1–RI.9; IS.10, the owner's "Issues
//! are facts of their objects", PLAN §0): what the stores keep of each live record, handed to `cratarr_domain::issues::record_issues`,
//! which alone decides each kind, words and level alike. Nothing here decides an issue: it reads, and the rule answers. Blocking.

use cratarr_domain::ids::FolderKey;
use std::collections::{HashMap, HashSet};

use cratarr_domain::issues::{self, Issue, Known, Record, Tracks};

use cratarr_domain::ids::served as ids;
use cratarr_discography::discography_catalogue::CatalogueRecordRows;
use cratarr_base::app::base_data::BaseData;
use cratarr_discography::discography_data::UserDataOverrides;

/// One record's issue, with what Health lists it by (its artist) and what its fix asks with (a release group, Tracks missing's).
#[derive(Debug, Clone, PartialEq)]
pub struct Issued {
    pub issue: Issue,
    pub record: String,
    pub artist: String,
    pub release_group: Option<String>,
    /// The sources the words store asked about it, each answered or not, as kept (RI.4 (b): No genre's sheet says them).
    pub asked: Vec<(String, bool)>,
}

/// Every live record's issues (`only`: that record's alone, by its `al-<id>`), each kind by the one rule, records by id, with the
/// records still `short` and those `held` complete as Health's host answers them. A record it can't name has none.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
pub fn of(library: &cratarr_index::serve::library::Library, catalogue: &std::sync::Arc<cratarr_store::catalogue::Catalogue>, userdata: &cratarr_store::userdata::UserData, only: Option<&str>, short: &super::health_host::RecordsShort, held: &HashSet<String>) -> anyhow::Result<Vec<Issued>> {
    let number = match only {
        Some(id) => match ids::record_number(id) {
            Some(n) => Some(n),
            None => return Ok(Vec::new()),
        },
        None => None,
    };
    let subject_of = |id: &str| format!("album:{id}");
    let kinds = library.kinds();
    let sure = |folder: i64| cratarr_domain::serve::library::kind_in(&kinds, FolderKey::of_row(folder)).0 != cratarr_domain::settings::LibraryKind::Incoming;
    let kept = catalogue.issues_known(number, &sure)?;
    // One record's alone where one is asked for: each of these is a whole library's else.
    let lastfm = match only {
        Some(id) => (!userdata.words_of(&subject_of(id), "lastfm")?.is_empty()).then(|| subject_of(id)).into_iter().collect(),
        None => userdata.subjects_with_words("lastfm")?,
    };
    let asked = userdata.asked_all(only.map(subject_of).as_deref())?;
    let hand = match only {
        Some(id) => HashMap::from([(id.to_string(), userdata.overrides_of(id)?)]),
        None => userdata.overrides()?,
    };
    let stored = cratarr_records::app::words::stored(catalogue)?;
    let coverless = library.coverless(only)?;
    let named: HashMap<String, (String, String, Vec<(Option<u32>, Option<u32>)>)> =
        library.numbering(only)?.into_iter().map(|(id, name, artist, numbers)| (id, (name, artist, numbers))).collect();
    let totals = library.track_totals(only)?;
    // A had record's year by the one rule, as its files read now (FINDINGS-SF: never stored).
    let years = match only {
        Some(id) => library.album_years_of(&[id.to_string()])?,
        None => library.every_album_years()?,
    };
    let mut out = Vec::new();
    for k in kept {
        let id = ids::record(k.record);
        let subject = subject_of(&id);
        let listed = named.get(&id);
        let (title, artist) = listed.map_or((k.title.clone(), k.artist.clone()), |(name, artist, _)| (name.clone(), artist.clone()));
        let record = Record { id: id.clone(), title, had: k.had, live: true };
        let mut references = k.references;
        references.lastfm_words = lastfm.contains(&subject);
        // The hand's genre list as kept (GEN.23: a hand list is final), at once; else the store's as last built (GEN.22).
        let genres: Vec<String> = match hand.get(&id).and_then(|o| o.genres.clone()) {
            Some(list) => list,
            None => stored
            .records
            .get(&id)
            .and_then(|w| w.kinds.iter().find(|kw| kw.kind == cratarr_base::app::words::store::Kind::Genre))
            .map(|kw| kw.words.iter().map(|w| w.word.clone()).collect())
            .unwrap_or_default(),
        };
        let made = if k.had { years.get(&id).and_then(|y| y.shown).map(|y| y as i32).or(k.made) } else { k.made };
        let year = cratarr_domain::facts::record_year(hand.get(&id).and_then(|o| o.year).map(|y| y as i32), k.had, made, &k.years, k.pick.as_ref());
        let files = listed.is_some() && !coverless.contains(&id);
        let picture = cratarr_domain::picture::resolve(k.cover.as_ref().map(|(how, source)| (how.as_str(), source.as_str())), files.then_some("files"));
        let (tracks, release_group) = match short.get(&id) {
            Some(i) => {
                let discs = i.missing.iter().any(|m| m.0 > 1);
                let missing = i.missing.iter().map(|(d, t, title)| if discs { format!("Disc {d} · {t:02} · {title}") } else { format!("{t:02} · {title}") }).collect();
                (Tracks::Judged { has: i.has as u32, of: i.of as u32, missing }, i.release_group.clone())
            }
            None if held.contains(&id) => (Tracks::Judged { has: 0, of: 0, missing: Vec::new() }, None),
            None => (Tracks::Numbers { numbers: listed.map(|l| l.2.clone()).unwrap_or_default(), totals: totals.get(&id).cloned().unwrap_or_default() }, None),
        };
        let known = Known { references, genres, year, picture, credited: k.credited, tracks };
        let asked_of = asked.get(&subject).cloned().unwrap_or_default();
        for issue in issues::record_issues(&record, &known) {
            let release_group = (issue.key == "library:incomplete").then(|| release_group.clone()).flatten();
            let asked = if issue.key == "library:genre" { asked_of.clone() } else { Vec::new() };
            out.push(Issued { issue, record: id.clone(), artist: artist.clone(), release_group, asked });
        }
    }
    Ok(out)
}
