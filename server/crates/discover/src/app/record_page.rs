//! The Bandcamp page of a record not had, through its artists' linked accounts (BC-14): the page an account lists by the record's
//! title (`cratarr_domain::listed_pages`) is read once, and is the record's only where its tracks are the record's
//! (`cratarr_domain::facts::agree`). A job of the record's open or Want (SRC-1), after the record's own read, whose list the page is
//! held against. A page Discover found by the title already (LOOK-4) is looked at first.

use std::sync::Arc;

use anyhow::Result;
use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_discography::discography_catalogue::facts::of_ref;
use cratarr_discography::discography_catalogue::{CatalogueCredits, CatalogueRecordRows, CatalogueReferences, CatalogueTracklists};
use cratarr_domain::facts::{RefTrack, Reference, agree};
use cratarr_domain::ids::{AlbumKey, served};
use cratarr_domain::listed_pages::{Titled, pages};
use cratarr_outside::app::outside::{By, Source};
use cratarr_records::app::records_catalogue::RecordsCatalogue;
use cratarr_records::app::references::READ_KIND;
use cratarr_store::app::switches::{BANDCAMP, is_on};
use cratarr_store::catalogue::Catalogue;
use cratarr_store::userdata::UserData;

use crate::bandcamp_found::UserDataBandcampFound;

use super::discover::{BegunFor, read_linked};
use super::linked::{Account, account_of, listed};

/// The job's kind (`app::tasks`): one a record.
pub const KIND: &str = "record:page";
/// The fact a page whose tracks are not the record's is remembered by: asked for the record, none. It is read again a month later.
const PAGE: &str = "page";
const AGAIN_SECS: i64 = 30 * 86_400;

/// A record not had with no page on Bandcamp, as its page is looked for: its id now, its title and type, the lists its sources give
/// it, the page Discover found for its release group, and its artists' accounts.
struct Lacking {
    id: i64,
    title: String,
    kind: Option<String>,
    lists: Vec<Vec<RefTrack>>,
    found: Option<String>,
    accounts: Vec<Account>,
}

/// The page of a record opened or wanted looked for where it has none: a job begun here, never waited for. One whose list is kept and
/// whom no account and no find of Discover's leads to a page has nothing to look for; to one with no list yet, its read may bring both.
pub async fn begin(cat: Arc<Catalogue>, told: BegunFor, record: i64) {
    if !is_on(BANDCAMP) {
        return;
    }
    let (c, ud) = (cat.clone(), told.userdata.clone());
    let lacks = cratarr_core::run::spawn_blocking(move || lacking(&c, &ud, record)).await.ok().and_then(Result::ok).flatten();
    if !lacks.is_some_and(|l| l.lists.is_empty() || l.found.is_some() || !l.accounts.is_empty()) {
        return;
    }
    let key = served::record(record);
    if let Ok(handle) = cratarr_runner::runner().begin_keyed(KIND, &key, None) {
        let _ = cratarr_runner::jobs::run(Arc::new(handle), move |running| async move {
            cratarr_runner::runner().until_ended(READ_KIND, &key).await;
            let by = By::job(told.records.outside(), running.job());
            let page = look(&cat, &told.userdata, Some(&told), record, &by, cratarr_core::app::moment::now_secs()).await?;
            Ok(serde_json::json!({ "page": page }))
        });
    }
}

/// `record` as its page is looked for; none where it is had, or has any page of Bandcamp's already, however that was found. Blocking.
fn lacking(cat: &Catalogue, ud: &UserData, record: i64) -> Result<Option<Lacking>> {
    let Some(row) = cat.record(record)?.filter(|r| !r.had) else { return Ok(None) };
    let refs = cat.references_of(&served::record(row.id))?;
    if refs.iter().any(|(r, _)| r.source == "bandcamp") {
        return Ok(None);
    }
    let lists = cat.lists_kept(row.id)?.into_iter().filter(|l| !l.guessed && !l.tracks.is_empty()).map(|l| l.tracks).collect();
    let mut found = None;
    for (group, _) in refs.iter().filter(|(r, _)| r.source == "musicbrainz" && r.kind == "release-group") {
        found = found.or(ud.bandcamp_found_for(&AlbumKey::group(&group.value))?);
    }
    let mut accounts = Vec::new();
    for (artist, _) in cat.record_credits_named(row.id)? {
        accounts.extend(account_of(cat, &served::artist(artist))?);
    }
    Ok(Some(Lacking { id: row.id, title: row.title, kind: row.kind, lists, found, accounts }))
}

/// Whether Bandcamp is to be left alone now (its turn held: a bot check, its own rest).
fn held(by: &By) -> bool {
    by.outside().turn(Source::Bandcamp).paused_until().is_some()
}

/// The record's page, looked for now: the one Discover found, then the one each of its artists' accounts lists by its title, that
/// account's list read again where it is due (LOOK-4's month). The page that is the record's from now on.
async fn look(cat: &Arc<Catalogue>, ud: &Arc<UserData>, told: Option<&BegunFor>, record: i64, by: &By, now: i64) -> Result<Option<String>> {
    let (c, u) = (cat.clone(), ud.clone());
    let lacks = cratarr_core::run::spawn_blocking(move || lacking(&c, &u, record)).await??;
    let Some(l) = lacks.filter(|l| !l.lists.is_empty()) else { return Ok(None) };
    if let Some(page) = &l.found
        && takes(cat, ud, &l, page, by, now).await?
    {
        return Ok(Some(page.clone()));
    }
    for account in &l.accounts {
        if let (Account::Here(artist, read_at), false) = (account, held(by)) {
            read_linked(cat, told, artist, *read_at, by.clone()).await;
        }
        let (c, asker, a) = (cat.clone(), by.clone(), account.clone());
        let list = cratarr_core::run::spawn_blocking(move || listed(&c, &asker, &a)).await??;
        let titles: Vec<&str> = list.iter().map(|(title, _)| title.as_str()).collect();
        let at = pages(&[Titled { title: &l.title, kind: l.kind.as_deref() }], &titles).into_iter().next().flatten();
        let Some((_, page)) = at.map(|i| &list[i]) else { continue };
        if takes(cat, ud, &l, page, by, now).await? {
            return Ok(Some(page.clone()));
        }
    }
    Ok(None)
}

/// Whether the record takes `page` for its own: read once, and kept with its tracks and its tags where they are the tracks of one of
/// the record's lists (BC-8's check); one that is not is remembered as such. Nothing is read of another record's page.
async fn takes(cat: &Arc<Catalogue>, ud: &Arc<UserData>, l: &Lacking, page: &str, by: &By, now: i64) -> Result<bool> {
    let (id, page) = (l.id, Ref::new("bandcamp", "album", page));
    let (c, p) = (cat.clone(), page.clone());
    if held(by) || !cratarr_core::run::spawn_blocking(move || free(&c, id, &p, now)).await?? {
        return Ok(false);
    }
    let read = cratarr_records::app::references_door::read(Some(ud), Some(by.outside()), page.clone(), by.clone()).await?;
    let (tracks, _, more) = read.unwrap_or_default();
    let own = l.lists.iter().any(|list| agree(list, &tracks)).then_some(tracks);
    let (c, p) = (cat.clone(), page.clone());
    let taken = cratarr_core::run::spawn_blocking(move || keep(&c, id, &p, own, now)).await??;
    if taken {
        cratarr_records::app::words::keep_bandcamp_read(Some(cat.clone()), Some(ud.clone()), &page.value, &more.tags).await;
    }
    Ok(taken)
}

/// Whether `page` may be read for record `id`: no record's yet, and not read for this one within the month. Blocking.
fn free(cat: &Catalogue, id: i64, page: &Ref, now: i64) -> Result<bool> {
    let of = of_ref(&page.kind, &page.value);
    let read = cat.facts_said(id)?.iter().any(|s| s.fact == PAGE && s.source == page.source && s.of == of && now - s.at < AGAIN_SECS);
    Ok(!read && cat.subject_of(page)?.is_empty())
}

/// A page read, kept: with its `tracks`, as the record's own, but where the record got one while this was read (one a person pasted is
/// never replaced); with none, that it is not the record's. Whether it is the record's now. Blocking.
fn keep(cat: &Catalogue, id: i64, page: &Ref, tracks: Option<Vec<RefTrack>>, now: i64) -> Result<bool> {
    let Some(tracks) = tracks else {
        cat.file().write_blocking(|tx| cat.said(tx, id, PAGE, &page.source, &of_ref(&page.kind, &page.value), None, now))?;
        return Ok(false);
    };
    let subject = served::record(id);
    if cat.references_of(&subject)?.iter().any(|(r, _)| r.source == page.source) {
        return Ok(false);
    }
    cat.file().write_blocking(|tx| {
        let own = cat.set_reference(tx, &subject, page, "link")?;
        if own {
            cat.keep_list(tx, id, &Reference::new(&page.source, &page.kind, &page.value), &tracks, now)?;
        }
        Ok(own)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bandcamp_found::UserDataBandcampFound;
    use cratarr_catalogue::catalogue::identity::Ref;
    use cratarr_core::app::reach::stand_ins::Asked;
    use cratarr_discography::discography_catalogue::records::Listing;
    use cratarr_discography::discography_catalogue::{CatalogueArtistLists, CatalogueArtists, CatalogueRecordRows, CatalogueReferences, CatalogueTracklists};
    use cratarr_domain::facts::{RefTrack, Reference};
    use cratarr_domain::ids::{AlbumKey, ArtistId, served};
    use cratarr_outside::app::fake::Fake;
    use cratarr_outside::app::outside::By;
    use cratarr_records::app::records_catalogue::RecordsCatalogue;
    use cratarr_records::app::references::TestState;
    use cratarr_store::userdata::UserData;

    const T: i64 = 1_772_539_200;
    const ITS: [&str; 2] = ["Slack Water", "Neap"];
    const OTHERS: [&str; 2] = ["Slack Water", "Spring Tide"];

    /// An account on Bandcamp at `host`: its albums, each a title and the tracks on its page.
    fn account(host: &'static str, albums: &'static [(&'static str, [&'static str; 2])]) -> Arc<Fake> {
        let path = |title: &str| format!("/album/{}", title.to_lowercase().replace(' ', "-"));
        Fake::new(Arc::new(move |a: &Asked| {
            let page = albums.iter().find(|(title, _)| a.path == path(title));
            Some(match page {
                _ if a.host != host => (404, String::new()),
                Some((title, tracks)) => {
                    let tracks: Vec<_> = tracks.iter().zip(1..).map(|(t, n)| serde_json::json!({ "track_num": n, "title": t, "duration": 200.4 })).collect();
                    let data = serde_json::json!({ "artist": "Kite Theory", "current": { "title": title }, "trackinfo": tracks }).to_string();
                    (200, format!("<html><body><script data-tralbum=\"{}\"></script></body></html>", data.replace('"', "&quot;")))
                }
                None if a.path == "/" => {
                    let items: String = albums.iter().map(|(t, _)| format!("<li><a href=\"{}\"><p class=\"title\">{t}</p></a></li>", path(t))).collect();
                    (200, format!("<ol id=\"music-grid\">{items}</ol>"))
                }
                None => (404, String::new()),
            })
        }))
    }

    /// An artist here, linked to the account at `host` where one is given.
    fn artist(cat: &Catalogue, name: &str, host: Option<&str>) -> i64 {
        let id = cat.file().write_blocking(|tx| cat.artist_for(tx, name)).unwrap();
        if let Some(host) = host {
            let account = Ref::new("bandcamp", "artist", &format!("https://{host}"));
            assert!(cat.file().write_blocking(|tx| cat.set_reference(tx, &served::artist(id), &account, "link")).unwrap());
        }
        id
    }

    /// The release group of the `n`th record.
    fn group(n: usize) -> String {
        format!("00000000-0000-4000-8000-00000000f{n:03}")
    }

    /// A record of `artist`'s not had, the `n`th, its release's list kept where its tracks are given.
    fn record(cat: &Catalogue, artist: i64, n: usize, title: &str, tracks: Option<[&str; 2]>) -> i64 {
        let listing = Listing { title: title.into(), artist: "Kite Theory".into(), kind: Some("Album".into()), refs: vec![Ref::new("musicbrainz", "release-group", &group(n))], ..Listing::default() };
        let made = cat.file().write_blocking(|tx| cat.keep_listing(tx, Some(ArtistId::from_raw(artist)), &[listing], "link")).unwrap();
        if let Some(tracks) = tracks {
            let list: Vec<RefTrack> = tracks.iter().zip(1..).map(|(t, position)| RefTrack { side: None, disc: 1, position, title: t.to_string(), length_ms: Some(200_000), recording: None }).collect();
            let release = Reference::new("musicbrainz", "release", &group(n).replace("-8000-", "-9000-"));
            cat.file().write_blocking(|tx| cat.keep_list(tx, made[0], &release, &list, T)).unwrap();
        }
        made[0]
    }

    /// The record's own pages on Bandcamp, and whether a list of Bandcamp's is kept for it.
    fn own(cat: &Catalogue, record: i64) -> (Vec<String>, bool) {
        let refs = cat.references_of(&served::record(record)).unwrap();
        let listed = cat.lists_kept(record).unwrap().iter().any(|l| l.reference.source == "bandcamp");
        (refs.into_iter().filter(|(r, _)| r.source == "bandcamp").map(|(r, _)| r.value).collect(), listed)
    }

    /// The pages of Bandcamp asked for, in their order.
    fn asked(fake: &Fake) -> Vec<String> {
        fake.asked().into_iter().filter(|a| a.source == "bandcamp").map(|a| a.path).collect()
    }

    /// BC-14: a record takes the page its artist's account lists by its title where the tracks are its own, with that page's list. One
    /// whose tracks are others' stays without, and is read again a month later; one with no list of its own, no such title there, or a
    /// page a person pasted has nothing read for it.
    #[tokio::test(start_paused = true)]
    async fn a_record_takes_the_listed_page_whose_tracks_are_its_own() {
        const HOST: &str = "tidewrack.bandcamp.com";
        let _state = TestState::set().await;
        let fake = account(HOST, &[("Night Walks", ITS), ("Answered", OTHERS), ("Unread", ITS), ("By Hand", ITS)]);
        let (by, ud) = (By::faked(&fake), Arc::new(UserData::open(None).unwrap()));
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let kite = artist(&cat, "Kite Theory", Some(HOST));
        let records = [("Night Walks", Some(ITS)), ("Answered", Some(ITS)), ("Unread", None), ("Pier", Some(ITS)), ("By Hand", Some(ITS))];
        let made: Vec<i64> = records.iter().enumerate().map(|(n, (title, tracks))| record(&cat, kite, n, title, *tracks)).collect();
        let pasted = Ref::new("bandcamp", "album", &format!("https://{HOST}/album/pasted"));
        assert!(cat.file().write_blocking(|tx| cat.set_reference(tx, &served::record(made[4]), &pasted, "hand")).unwrap());
        let mut took = Vec::new();
        for id in &made {
            took.push(look(&cat, &ud, None, *id, &by, T).await.unwrap());
        }
        let walks = format!("https://{HOST}/album/night-walks");
        assert_eq!(took, [Some(walks.clone()), None, None, None, None]);
        assert_eq!(made.iter().map(|id| own(&cat, *id)).collect::<Vec<_>>(), [(vec![walks], true), (vec![], false), (vec![], false), (vec![], false), (vec![pasted.value], false)]);
        assert_eq!(asked(&fake), ["/", "/album/night-walks", "/album/answered"], "the account once, and only the pages that may be a record's");
        let read_at = || cat.facts_said(made[1]).unwrap().into_iter().find(|s| s.fact == PAGE).map(|s| s.at);
        for (days, read) in [(29, T), (31, T + 31 * 86_400)] {
            assert_eq!(look(&cat, &ud, None, made[1], &by, T + days * 86_400).await.unwrap(), None);
            assert_eq!(read_at(), Some(read), "{days} days later");
        }
    }

    /// BC-14: the page Discover found by the title is looked at before any account's, for an artist linked to none; a page that is
    /// another record's already is left to it.
    #[tokio::test(start_paused = true)]
    async fn the_page_discover_found_is_looked_at_first() {
        const HOST: &str = "paperquay.bandcamp.com";
        let _state = TestState::set().await;
        let fake = account(HOST, &[("Slow Boat", ITS)]);
        let (by, ud) = (By::faked(&fake), Arc::new(UserData::open(None).unwrap()));
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let quay = artist(&cat, "Paper Quay", None);
        let page = format!("https://{HOST}/album/slow-boat");
        let [first, second] = [1, 2].map(|n| record(&cat, quay, n, &format!("Slow Boat {n}"), Some(ITS)));
        for n in [1, 2] {
            ud.file().write_blocking(|tx| ud.set_bandcamp_found(tx, &AlbumKey::group(&group(n)), T, Some(&page))).unwrap();
        }
        assert_eq!(look(&cat, &ud, None, first, &by, T).await.unwrap(), Some(page.clone()));
        assert_eq!(look(&cat, &ud, None, second, &by, T).await.unwrap(), None);
        assert_eq!((own(&cat, first), own(&cat, second)), ((vec![page], true), (vec![], false)));
        assert_eq!(asked(&fake), ["/album/slow-boat"]);
    }
}
