//! How a copy waiting in Incoming stands against what is kept (C37a, RF2): read from the served library's copies and the catalogue's
//! editions together.

use anyhow::Result;
use cratarr_catalogue::catalogue_ext::CatalogueExt;
use cratarr_domain::ids::FolderKey;
use cratarr_domain::ids::served as ids;
use cratarr_index::serve::copies;
use cratarr_index::serve::library::Library;
use cratarr_store::catalogue::Catalogue;

use crate::discography_catalogue::DiscographyCatalogue;

/// RF2 (RB2): Incoming copies of records kept nowhere else, each another record's copy all the same, split from it only by missing
/// tags (production's five: Music's untagged MP3 against Lidarr's FLAC). Of the other live records of a copy's names with a copy in
/// one of the main libraries `mains` (`Catalogue::editions_of`), the first such copy whose tracks pair with the copy's files one for
/// one, as Replace pairs them (`incoming::pair`, as 0.16's Replace did): every track of each a pair, none left over. By album, the
/// other record's album and that copy. A copy none pairs with whole is another edition (OQ1): left out. Blocking.
pub fn paired_editions(library: &Library, catalogue: &Catalogue, waiting: &[(String, copies::Copy)], mains: &[i64]) -> Result<std::collections::HashMap<String, (String, copies::Copy)>> {
    let mut out = std::collections::HashMap::new();
    let records: Vec<i64> = waiting.iter().filter_map(|(album, _)| ids::record_number(album)).collect();
    let editions = catalogue.editions_of(&records, &mains.iter().copied().map(FolderKey::of_row).collect::<Vec<_>>())?;
    if editions.is_empty() {
        return Ok(out);
    }
    let facts = |folder: FolderKey, dir: &str| -> Result<Vec<cratarr_domain::incoming::TrackFacts>> {
        Ok(catalogue.copy_read(folder, dir)?.into_iter().map(|(rel, tags, ms)| cratarr_domain::incoming::TrackFacts::of(&cratarr_domain::naming::Tags(tags), &rel, ms)).collect())
    };
    for (album, waiting) in waiting {
        let Some(others) = ids::record_number(album).and_then(|r| editions.get(&r)) else { continue };
        let new = facts(waiting.folder, &waiting.dir)?;
        'others: for &other in others {
            let id = ids::record(other);
            for kept in library.copies_of(&id)?.into_iter().filter(|c| c.kind == cratarr_domain::settings::LibraryKind::Main && mains.contains(&c.folder.number())) {
                let old = facts(kept.folder, &kept.dir)?;
                let paired = cratarr_domain::incoming::pair(&old, &new);
                if !old.is_empty() && paired.added.is_empty() && paired.retired.is_empty() {
                    out.insert(album.clone(), (id, kept));
                    break 'others;
                }
            }
        }
    }
    Ok(out)
}

/// How each of these Incoming copies stands (C37a; RF2): against the copy that plays its record for most among its kept ones
/// (`copies::against`); else, its record kept nowhere else, against another record's copy in a main library its tracks pair with
/// one for one (`paired_editions`), as a copy of one record stands. Whether it is better, and that copy; none where neither: the
/// badge, Health's better copies and records in two libraries, the intake card and Replace all read this. Blocking.
pub fn stands_of(library: &Library, catalogue: &Catalogue, waiting: &[(String, copies::Copy)], mains: &[i64]) -> Result<Vec<Option<(bool, copies::Copy)>>> {
    let mut out = Vec::with_capacity(waiting.len());
    let mut alone = Vec::new();
    for (album, c) in waiting {
        let held = library.copies_of(album)?;
        let stand = copies::against(&held, c).map(|(better, kept)| (better, kept.clone()));
        if stand.is_none() && c.kind == cratarr_domain::settings::LibraryKind::Incoming && held.iter().all(|h| h.kind == cratarr_domain::settings::LibraryKind::Incoming) {
            alone.push((album.clone(), c.clone()));
        }
        out.push(stand);
    }
    let paired = paired_editions(library, catalogue, &alone, mains)?;
    for ((album, c), stand) in waiting.iter().zip(&mut out) {
        if stand.is_none()
            && let Some((_, kept)) = paired.get(album)
        {
            let both = [kept.clone(), c.clone()];
            *stand = copies::against(&both, c).map(|(better, kept)| (better, kept.clone()));
        }
    }
    Ok(out)
}
